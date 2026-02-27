use anyhow::Context;
use std::process::Command;

/// Check if a GitHub repo exists.
pub fn repo_exists(owner: &str, name: &str) -> anyhow::Result<bool> {
    let status = Command::new("gh")
        .args(["repo", "view", &format!("{owner}/{name}"), "--json", "name"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .context("Failed to run `gh`. Is the GitHub CLI installed and authenticated?")?;
    Ok(status.success())
}

/// Create a new public GitHub repo under the authenticated user.
pub fn repo_create(name: &str, description: &str) -> anyhow::Result<()> {
    let status = Command::new("gh")
        .args([
            "repo",
            "create",
            name,
            "--public",
            "--description",
            description,
        ])
        .status()
        .context("Failed to run `gh repo create`")?;
    if !status.success() {
        anyhow::bail!("`gh repo create {name}` failed");
    }
    Ok(())
}

/// Create a GitHub release on a repo and upload asset files.
pub fn release_create(
    repo: &str,
    tag: &str,
    title: &str,
    files: &[&str],
) -> anyhow::Result<()> {
    let mut args = vec![
        "release".to_string(),
        "create".to_string(),
        tag.to_string(),
        "--repo".to_string(),
        repo.to_string(),
        "--title".to_string(),
        title.to_string(),
    ];
    for f in files {
        args.push(f.to_string());
    }

    let status = Command::new("gh")
        .args(&args)
        .status()
        .context("Failed to run `gh release create`")?;
    if !status.success() {
        anyhow::bail!("`gh release create {tag}` on {repo} failed");
    }
    Ok(())
}

#[derive(Debug, serde::Deserialize)]
pub struct RepoInfo {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
}

/// List repos for a user, optionally filtered by language.
pub fn repo_list(owner: &str, language: Option<&str>) -> anyhow::Result<Vec<RepoInfo>> {
    let mut args = vec![
        "repo",
        "list",
        owner,
        "--json",
        "name,description",
        "--limit",
        "200",
    ];
    if let Some(lang) = language {
        args.push("--language");
        args.push(lang);
    }

    let output = Command::new("gh")
        .args(&args)
        .output()
        .context("Failed to run `gh repo list`")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("`gh repo list` failed: {stderr}");
    }

    let repos: Vec<RepoInfo> = serde_json::from_slice(&output.stdout)
        .context("Failed to parse `gh repo list` output")?;
    Ok(repos)
}

/// Add a topic to a repo.
pub fn repo_add_topic(owner: &str, repo: &str, topic: &str) -> anyhow::Result<()> {
    let status = Command::new("gh")
        .args([
            "repo",
            "edit",
            &format!("{owner}/{repo}"),
            "--add-topic",
            topic,
        ])
        .status()
        .context("Failed to run `gh repo edit`")?;
    if !status.success() {
        anyhow::bail!("`gh repo edit --add-topic {topic}` failed for {owner}/{repo}");
    }
    Ok(())
}
