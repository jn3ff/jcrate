use anyhow::Context;

pub fn run(crate_name: &str) -> anyhow::Result<()> {
    let status = std::process::Command::new("cargo")
        .args(["add", crate_name, "--registry", "jcrate"])
        .status()
        .context("Failed to run `cargo add`")?;

    if !status.success() {
        anyhow::bail!(
            "`cargo add {crate_name} --registry jcrate` failed. \
             Is the jcrate registry configured? Run `jcrate init` first."
        );
    }

    Ok(())
}
