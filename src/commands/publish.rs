use anyhow::Context;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

use crate::config;
use crate::gh;
use crate::index::{self, IndexDep, IndexEntry};

#[derive(Debug, Clone, Copy)]
pub enum Bump {
    Major,
    Minor,
    Patch,
}

pub fn run(bump: Bump, with_push: bool) -> anyhow::Result<()> {
    let cfg = config::ensure_configured()?;

    // 1. Read crate name + current version from Cargo.toml
    let manifest_path = Path::new("Cargo.toml");
    if !manifest_path.exists() {
        anyhow::bail!("No Cargo.toml found. Are you in a crate directory?");
    }

    let manifest_text = std::fs::read_to_string(manifest_path)?;
    let mut doc = manifest_text
        .parse::<toml_edit::DocumentMut>()
        .context("Failed to parse Cargo.toml")?;

    let crate_name = doc["package"]["name"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("Missing [package].name in Cargo.toml"))?
        .to_string();

    let current_version = doc["package"]["version"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("Missing [package].version in Cargo.toml"))?
        .to_string();

    // 2. Compute new version
    let new_version = bump_version(&current_version, bump)?;
    println!("Bumping {crate_name}: {current_version} -> {new_version}");

    // 3. Update version in Cargo.toml (lossless edit)
    doc["package"]["version"] = toml_edit::value(&new_version);
    std::fs::write(manifest_path, doc.to_string())?;
    println!("Updated Cargo.toml");

    // 4. Git commit the version bump
    let tag = format!("v{new_version}");
    run_git(&["add", "Cargo.toml"])?;
    run_git(&["commit", "-m", &format!("release {crate_name} {tag}")])?;
    println!("Committed version bump");

    // 5. Git tag
    run_git(&["tag", "-a", &tag, "-m", &format!("{crate_name} {tag}")])?;
    println!("Created tag {tag}");

    // 6. Push the tag (always)
    if with_push {
        println!("Pushing branch to origin...");
        run_git(&["push"])?;
    }
    println!("Pushing tag {tag} to origin...");
    run_git(&["push", "origin", &tag])?;

    // 7. Run cargo package
    println!("Packaging crate...");
    let status = std::process::Command::new("cargo")
        .args(["package", "--allow-dirty"])
        .status()
        .context("Failed to run `cargo package`")?;
    if !status.success() {
        anyhow::bail!("`cargo package` failed");
    }

    let crate_file = format!("target/package/{crate_name}-{new_version}.crate");
    if !Path::new(&crate_file).exists() {
        anyhow::bail!("Expected .crate file not found: {crate_file}");
    }

    // 8. Compute SHA256 checksum
    let crate_bytes = std::fs::read(&crate_file)?;
    let cksum = format!("{:x}", Sha256::digest(&crate_bytes));

    // 9. Extract dependency metadata
    let deps = extract_deps(&crate_name)?;

    // 10. Extract features from Cargo.toml
    let features = extract_features(manifest_path)?;

    // 11. Create GitHub release on jcrate-index with .crate file
    let release_tag = format!("{crate_name}-{new_version}");
    let repo = format!("{}/jcrate-index", cfg.github_username);
    let title = format!("{crate_name} v{new_version}");
    println!("Uploading .crate to GitHub release {release_tag}...");
    gh::release_create(&repo, &release_tag, &title, &[&crate_file])?;

    // 12. Update index
    println!("Updating index...");
    let index_dir = index::ensure_index_repo(&cfg.github_username)?;

    let entry = IndexEntry {
        name: crate_name.clone(),
        vers: new_version.clone(),
        deps,
        cksum,
        features,
        yanked: false,
    };

    index::write_crate_entry(&index_dir, &entry)?;
    index::git_commit_and_push(
        &index_dir,
        &format!("publish {crate_name} v{new_version}"),
    )?;

    println!();
    println!("Published {crate_name} v{new_version} to jcrate!");
    println!("  Tag:     {tag}");
    println!("  Release: https://github.com/{repo}/releases/tag/{release_tag}");

    Ok(())
}

fn bump_version(version: &str, bump: Bump) -> anyhow::Result<String> {
    let parts: Vec<&str> = version.split('.').collect();
    if parts.len() != 3 {
        anyhow::bail!("Version '{version}' is not valid semver (expected X.Y.Z)");
    }

    let major: u64 = parts[0].parse().context("Invalid major version")?;
    let minor: u64 = parts[1].parse().context("Invalid minor version")?;
    let patch: u64 = parts[2].parse().context("Invalid patch version")?;

    let (major, minor, patch) = match bump {
        Bump::Major => (major + 1, 0, 0),
        Bump::Minor => (major, minor + 1, 0),
        Bump::Patch => (major, minor, patch + 1),
    };

    Ok(format!("{major}.{minor}.{patch}"))
}

fn run_git(args: &[&str]) -> anyhow::Result<()> {
    let status = std::process::Command::new("git")
        .args(args)
        .status()
        .with_context(|| format!("Failed to run: git {}", args.join(" ")))?;
    if !status.success() {
        anyhow::bail!("git {} failed", args.join(" "));
    }
    Ok(())
}

/// Extract dependency info from cargo metadata.
fn extract_deps(crate_name: &str) -> anyhow::Result<Vec<IndexDep>> {
    let output = std::process::Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()
        .context("Failed to run `cargo metadata`")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("`cargo metadata` failed: {stderr}");
    }

    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).context("Failed to parse cargo metadata")?;

    let packages = metadata["packages"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("No packages in cargo metadata"))?;

    let pkg = packages
        .iter()
        .find(|p| p["name"].as_str() == Some(crate_name))
        .ok_or_else(|| anyhow::anyhow!("Crate '{crate_name}' not found in cargo metadata"))?;

    let raw_deps = match pkg["dependencies"].as_array() {
        Some(d) => d,
        None => return Ok(Vec::new()),
    };

    let mut deps = Vec::new();
    for dep in raw_deps {
        let kind = dep["kind"].as_str().unwrap_or("normal");
        // Skip dev dependencies from the index — they're not needed for resolution
        if kind == "dev" {
            continue;
        }

        let name = dep["name"].as_str().unwrap_or_default().to_string();
        let req = dep["req"].as_str().unwrap_or("*").to_string();

        let features: Vec<String> = dep["features"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();

        let optional = dep["optional"].as_bool().unwrap_or(false);
        let default_features = dep["uses_default_features"].as_bool().unwrap_or(true);

        let target = dep["target"].as_str().map(String::from);

        // If the dep comes from a non-default registry, record it
        let registry = dep["registry"].as_str().map(String::from);

        deps.push(IndexDep {
            name,
            req,
            features,
            optional,
            default_features,
            target,
            kind: kind.to_string(),
            registry,
        });
    }

    Ok(deps)
}

/// Extract features from Cargo.toml.
fn extract_features(manifest_path: &Path) -> anyhow::Result<BTreeMap<String, Vec<String>>> {
    let text = std::fs::read_to_string(manifest_path)?;
    let manifest: toml::Value = toml::from_str(&text)?;

    let mut features = BTreeMap::new();

    if let Some(feat_table) = manifest.get("features").and_then(|f| f.as_table()) {
        for (key, val) in feat_table {
            let vals: Vec<String> = val
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            features.insert(key.clone(), vals);
        }
    }

    Ok(features)
}
