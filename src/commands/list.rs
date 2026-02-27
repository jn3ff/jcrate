use crate::config;
use crate::gh;
use crate::index;

pub fn run(non_eligible: bool) -> anyhow::Result<()> {
    let cfg = config::ensure_configured()?;

    if non_eligible {
        return run_non_eligible(&cfg);
    }

    // List published crates from the index
    let index_dir = config::index_dir()?;
    if !index_dir.join(".git").exists() {
        println!("No local index found. Run `jcrate config --username <name>` first.");
        return Ok(());
    }

    // Pull latest
    let _ = index::ensure_index_repo(&cfg.github_username);

    let crates = index::list_all_crates(&index_dir)?;

    if crates.is_empty() {
        println!("No crates published to jcrate yet.");
        println!("Run `jcrate publish` inside a crate directory to publish one.");
        return Ok(());
    }

    println!("{} crate(s) in jcrate registry:\n", crates.len());
    for (name, versions) in &crates {
        let latest = versions.last().unwrap_or(&String::new()).clone();
        let version_list = versions.join(", ");
        println!("  {name}");
        println!("    latest:   {latest}");
        println!("    versions: {version_list}");
        println!();
    }

    Ok(())
}

fn run_non_eligible(cfg: &config::Config) -> anyhow::Result<()> {
    println!("Fetching your Rust repos from GitHub...");
    let repos = gh::repo_list(&cfg.github_username, Some("Rust"))?;

    if repos.is_empty() {
        println!("No Rust repositories found on GitHub for {}.", cfg.github_username);
        return Ok(());
    }

    // Get already-published crate names from the index
    let index_dir = config::index_dir()?;
    let published = if index_dir.join(".git").exists() {
        index::list_all_crates(&index_dir)?
    } else {
        std::collections::BTreeMap::new()
    };

    // Filter to repos not yet in the index
    let non_eligible: Vec<&gh::RepoInfo> = repos
        .iter()
        .filter(|r| !published.contains_key(&r.name))
        .collect();

    if non_eligible.is_empty() {
        println!("All your Rust repos are already published to jcrate!");
        return Ok(());
    }

    // Build display items for the selector
    let items: Vec<String> = non_eligible
        .iter()
        .map(|r| {
            match &r.description {
                Some(desc) if !desc.is_empty() => format!("{} — {}", r.name, desc),
                _ => r.name.clone(),
            }
        })
        .collect();

    println!("Select repos to mark as jcrate-eligible:\n");

    let selections = dialoguer::MultiSelect::new()
        .items(&items)
        .interact()?;

    if selections.is_empty() {
        println!("No repos selected.");
        return Ok(());
    }

    for &idx in &selections {
        let repo = &non_eligible[idx];
        println!("Marking {} as jcrate-eligible...", repo.name);
        gh::repo_add_topic(&cfg.github_username, &repo.name, "jcrate")?;
        println!("  Added 'jcrate' topic to {}/{}", cfg.github_username, repo.name);
    }

    println!();
    println!("Done! To publish these crates, cd into each repo and run `jcrate publish`.");

    Ok(())
}
