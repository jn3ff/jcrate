use crate::config::{self, Config};
use crate::gh;
use crate::index;

pub fn run(username: &str) -> anyhow::Result<()> {
    if username.is_empty() {
        anyhow::bail!("GitHub username cannot be empty");
    }

    // Save config
    let cfg = Config {
        github_username: username.to_string(),
    };
    config::save_config(&cfg)?;
    println!("Saved config: github_username = {username}");

    // Check if index repo exists on GitHub
    let repo_name = "jcrate-index";
    if gh::repo_exists(username, repo_name)? {
        println!("Index repo {username}/{repo_name} already exists.");
    } else {
        println!("Creating index repo {username}/{repo_name} on GitHub...");
        gh::repo_create(repo_name, "jcrate personal crate registry index")?;
        println!("Created {username}/{repo_name}");
    }

    // Clone or pull the index repo
    println!("Syncing index repo locally...");
    let index_dir = index::ensure_index_repo(username)?;

    // Initialize config.json if needed
    index::init_index_config(&index_dir, username)?;

    println!();
    println!("jcrate is configured!");
    println!("  Config:    ~/.jcrate/config.toml");
    println!("  Index:     ~/.jcrate/index/");
    println!("  GitHub:    https://github.com/{username}/{repo_name}");
    println!();
    println!("Next steps:");
    println!("  1. Run `jcrate init` in a cargo project to register the registry");
    println!("  2. Run `jcrate publish` in a crate to publish it");

    Ok(())
}
