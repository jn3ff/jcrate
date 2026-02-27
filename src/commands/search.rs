use crate::config;
use crate::index;

pub fn run(query: &str) -> anyhow::Result<()> {
    let cfg = config::ensure_configured()?;
    let index_dir = config::index_dir()?;

    if !index_dir.join(".git").exists() {
        anyhow::bail!("No local index found. Run `jcrate config --username <name>` first.");
    }

    // Pull latest
    let _ = index::ensure_index_repo(&cfg.github_username);

    let crates = index::list_all_crates(&index_dir)?;
    let query_lower = query.to_lowercase();

    let matches: Vec<_> = crates
        .iter()
        .filter(|(name, _)| name.to_lowercase().contains(&query_lower))
        .collect();

    if matches.is_empty() {
        println!("No crates matching '{query}' found in jcrate registry.");
        return Ok(());
    }

    println!("Found {} crate(s) matching '{query}':\n", matches.len());
    for (name, versions) in matches {
        let latest = versions.last().unwrap_or(&String::new()).clone();
        println!("  {name} (latest: {latest})");
    }

    Ok(())
}
