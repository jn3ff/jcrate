use anyhow::Context;

pub fn run(crate_name: &str) -> anyhow::Result<()> {
    let status = std::process::Command::new("cargo")
        .args(["rm", crate_name])
        .status()
        .context("Failed to run `cargo rm`")?;

    if !status.success() {
        anyhow::bail!("`cargo rm {crate_name}` failed");
    }

    Ok(())
}
