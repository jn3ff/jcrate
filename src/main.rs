mod commands;
mod config;
mod gh;
mod index;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "jcrate", version, about = "Personal Rust crate ecosystem backed by GitHub")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Configure jcrate with your GitHub username and set up the index repo
    Config {
        /// Your GitHub username
        #[arg(long)]
        username: String,
    },

    /// Initialize the jcrate registry in a cargo project (or globally)
    Init {
        /// Register the registry globally in ~/.cargo/config.toml instead of per-project
        #[arg(long)]
        global: bool,
    },

    /// List crates in the jcrate registry
    List {
        /// Show GitHub repos NOT yet published to jcrate (interactive selector)
        #[arg(long)]
        non_eligible: bool,
    },

    /// Search for a crate in the jcrate registry
    Search {
        /// Search query (substring match on crate name)
        query: String,
    },

    /// Add a crate from the jcrate registry to the current project
    Add {
        /// Name of the crate to add
        crate_name: String,
    },

    /// Remove a crate dependency from the current project
    Remove {
        /// Name of the crate to remove
        crate_name: String,
    },

    /// Publish the current crate to the jcrate registry
    Publish {
        /// Bump the major version (X.0.0)
        #[arg(long, group = "bump")]
        major: bool,

        /// Bump the minor version (0.X.0)
        #[arg(long, group = "bump")]
        minor: bool,

        /// Bump the patch version (0.0.X) — this is the default
        #[arg(long, group = "bump")]
        patch: bool,

        /// Also push the current branch to origin before tagging
        #[arg(long)]
        with_push: bool,
    },
}

fn main() {
    let cli = Cli::parse();

    let result = match cli.command {
        Command::Config { username } => commands::configure::run(&username),
        Command::Init { global } => commands::init::run(global),
        Command::List { non_eligible } => commands::list::run(non_eligible),
        Command::Search { query } => commands::search::run(&query),
        Command::Add { crate_name } => commands::add::run(&crate_name),
        Command::Remove { crate_name } => commands::remove::run(&crate_name),
        Command::Publish {
            major,
            minor,
            patch: _,
            with_push,
        } => {
            let bump = if major {
                commands::publish::Bump::Major
            } else if minor {
                commands::publish::Bump::Minor
            } else {
                commands::publish::Bump::Patch
            };
            commands::publish::run(bump, with_push)
        }
    };

    if let Err(e) = result {
        eprintln!("error: {e:#}");
        std::process::exit(1);
    }
}
