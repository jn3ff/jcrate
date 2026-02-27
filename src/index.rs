use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::config;

/// One JSON line per version in the index file.
#[derive(Debug, Serialize, Deserialize)]
pub struct IndexEntry {
    pub name: String,
    pub vers: String,
    pub deps: Vec<IndexDep>,
    pub cksum: String,
    pub features: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub yanked: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct IndexDep {
    pub name: String,
    pub req: String,
    #[serde(default)]
    pub features: Vec<String>,
    #[serde(default)]
    pub optional: bool,
    #[serde(default = "default_true")]
    pub default_features: bool,
    pub target: Option<String>,
    #[serde(default = "default_kind")]
    pub kind: String,
    pub registry: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_kind() -> String {
    "normal".to_string()
}

/// Calculate the index path for a crate name (cargo registry convention).
/// - 1 char:  `1/<name>`
/// - 2 chars: `2/<name>`
/// - 3 chars: `3/<first-char>/<name>`
/// - 4+ chars: `<first-two>/<next-two>/<name>`
pub fn crate_index_path(name: &str) -> PathBuf {
    let lower = name.to_lowercase();
    match lower.len() {
        0 => panic!("empty crate name"),
        1 => PathBuf::from("1").join(&lower),
        2 => PathBuf::from("2").join(&lower),
        3 => PathBuf::from("3").join(&lower[..1]).join(&lower),
        _ => PathBuf::from(&lower[..2]).join(&lower[2..4]).join(&lower),
    }
}

/// Clone the index repo. If already cloned, pull latest.
pub fn ensure_index_repo(username: &str) -> anyhow::Result<PathBuf> {
    let dir = config::index_dir()?;

    if dir.join(".git").exists() {
        // Pull latest
        let status = std::process::Command::new("git")
            .args(["pull", "--ff-only"])
            .current_dir(&dir)
            .status()
            .context("Failed to pull index repo")?;
        if !status.success() {
            // Non-fatal: might have local changes, just warn
            eprintln!("warning: could not fast-forward index repo, continuing with local state");
        }
    } else {
        // Clone fresh
        std::fs::create_dir_all(&dir)?;
        let url = format!("https://github.com/{username}/jcrate-index.git");
        let status = std::process::Command::new("git")
            .args(["clone", &url, dir.to_str().unwrap()])
            .status()
            .context("Failed to clone index repo")?;
        if !status.success() {
            anyhow::bail!("git clone of {url} failed");
        }
    }

    Ok(dir)
}

/// Initialize the index repo with config.json if it doesn't exist yet.
pub fn init_index_config(index_dir: &Path, username: &str) -> anyhow::Result<()> {
    let config_json_path = index_dir.join("config.json");
    if config_json_path.exists() {
        return Ok(());
    }

    let config = serde_json::json!({
        "dl": format!("https://github.com/{username}/jcrate-index/releases/download/{{crate}}-{{version}}/{{crate}}-{{version}}.crate")
    });

    std::fs::write(&config_json_path, serde_json::to_string_pretty(&config)?)?;

    // git add, commit, push
    git_commit_and_push(index_dir, "Initialize jcrate index")?;

    Ok(())
}

/// Read all entries for a crate from its index file.
#[allow(dead_code)]
pub fn read_crate_entries(index_dir: &Path, name: &str) -> anyhow::Result<Vec<IndexEntry>> {
    let rel = crate_index_path(name);
    let path = index_dir.join(&rel);

    if !path.exists() {
        return Ok(Vec::new());
    }

    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("Failed to read index file: {}", path.display()))?;

    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let entry: IndexEntry =
            serde_json::from_str(line).with_context(|| format!("Bad index line: {line}"))?;
        entries.push(entry);
    }
    Ok(entries)
}

/// Append a new version entry to a crate's index file.
pub fn write_crate_entry(index_dir: &Path, entry: &IndexEntry) -> anyhow::Result<()> {
    let rel = crate_index_path(&entry.name);
    let path = index_dir.join(&rel);

    // Ensure parent dirs exist
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let line = serde_json::to_string(entry)? + "\n";

    // Append to the file
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)?;
    file.write_all(line.as_bytes())?;

    Ok(())
}

/// List all crate names in the index by scanning the directory structure.
pub fn list_all_crates(index_dir: &Path) -> anyhow::Result<BTreeMap<String, Vec<String>>> {
    let mut crates: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for entry in walkdir(index_dir)? {
        let content = match std::fs::read_to_string(&entry) {
            Ok(c) => c,
            Err(_) => continue,
        };
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if let Ok(idx_entry) = serde_json::from_str::<IndexEntry>(line) {
                crates
                    .entry(idx_entry.name.clone())
                    .or_default()
                    .push(idx_entry.vers.clone());
            }
        }
    }

    Ok(crates)
}

/// Simple recursive directory walk that skips .git and config.json.
fn walkdir(dir: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    if !dir.is_dir() {
        return Ok(files);
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();

        // Skip .git directory, config.json, and hidden files
        if name_str.starts_with('.') || name_str == "config.json" {
            continue;
        }

        if path.is_dir() {
            files.extend(walkdir(&path)?);
        } else if path.is_file() {
            files.push(path);
        }
    }
    Ok(files)
}

/// Git add all, commit, and push in the given directory.
pub fn git_commit_and_push(dir: &Path, message: &str) -> anyhow::Result<()> {
    let run = |args: &[&str]| -> anyhow::Result<()> {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(dir)
            .status()
            .with_context(|| format!("Failed to run: git {}", args.join(" ")))?;
        if !status.success() {
            anyhow::bail!("git {} failed", args.join(" "));
        }
        Ok(())
    };

    run(&["add", "-A"])?;
    run(&["commit", "-m", message])?;
    run(&["push"])?;

    Ok(())
}
