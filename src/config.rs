use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize)]
pub struct Config {
    pub github_username: String,
}

pub fn jcrate_dir() -> anyhow::Result<PathBuf> {
    let home = dirs::home_dir().ok_or_else(|| anyhow::anyhow!("Cannot determine home directory"))?;
    Ok(home.join(".jcrate"))
}

pub fn config_path() -> anyhow::Result<PathBuf> {
    Ok(jcrate_dir()?.join("config.toml"))
}

pub fn index_dir() -> anyhow::Result<PathBuf> {
    Ok(jcrate_dir()?.join("index"))
}

pub fn load_config() -> anyhow::Result<Config> {
    let path = config_path()?;
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("Cannot read {}", path.display()))?;
    toml::from_str(&text).context("Malformed ~/.jcrate/config.toml")
}

pub fn save_config(cfg: &Config) -> anyhow::Result<()> {
    let path = config_path()?;
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(&path, toml::to_string_pretty(cfg)?)?;
    Ok(())
}

/// Load config or bail with a helpful message if not configured yet.
pub fn ensure_configured() -> anyhow::Result<Config> {
    let path = config_path()?;
    if !path.exists() {
        anyhow::bail!("jcrate is not configured. Run `jcrate config --username <your-github-username>` first.");
    }
    load_config()
}
