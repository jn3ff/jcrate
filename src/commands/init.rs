use crate::config;
use std::path::Path;

pub fn run(global: bool) -> anyhow::Result<()> {
    let cfg = config::ensure_configured()?;

    let index_url = format!(
        "https://github.com/{}/jcrate-index",
        cfg.github_username
    );

    let registry_block = format!(
        "\n[registries.jcrate]\nindex = \"{index_url}\"\n"
    );

    if global {
        let cargo_home = dirs::home_dir()
            .ok_or_else(|| anyhow::anyhow!("Cannot determine home directory"))?
            .join(".cargo");
        std::fs::create_dir_all(&cargo_home)?;
        let config_path = cargo_home.join("config.toml");

        if has_jcrate_registry(&config_path)? {
            println!("jcrate registry already configured globally in ~/.cargo/config.toml");
            return Ok(());
        }

        append_to_file(&config_path, &registry_block)?;
        println!("Added [registries.jcrate] to ~/.cargo/config.toml");
    } else {
        // Per-project: .cargo/config.toml in current directory
        let cargo_dir = Path::new(".cargo");
        std::fs::create_dir_all(cargo_dir)?;
        let config_path = cargo_dir.join("config.toml");

        if has_jcrate_registry(&config_path)? {
            println!("jcrate registry already configured in .cargo/config.toml");
            return Ok(());
        }

        append_to_file(&config_path, &registry_block)?;
        println!("Added [registries.jcrate] to .cargo/config.toml");
    }

    println!();
    println!("You can now use:");
    println!("  cargo add <crate> --registry jcrate");
    println!("  jcrate add <crate>");

    Ok(())
}

fn has_jcrate_registry(path: &Path) -> anyhow::Result<bool> {
    if !path.exists() {
        return Ok(false);
    }
    let content = std::fs::read_to_string(path)?;
    Ok(content.contains("[registries.jcrate]"))
}

fn append_to_file(path: &Path, content: &str) -> anyhow::Result<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    file.write_all(content.as_bytes())?;
    Ok(())
}
