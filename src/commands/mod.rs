use clap::Subcommand;

use crate::utils::{file, journal};

pub mod base;
pub mod ci;
pub mod gitignore;
pub mod issue;
pub mod pr;
pub mod license;

pub mod add;
pub mod list;
pub mod preview;
pub mod shared;

#[derive(Subcommand)]
pub enum Command {
    /// Take back what the last `add` in this repository did
    Undo,

    /// Print a shell completion script
    Completions {
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },

    #[command(subcommand)]
    /// Add templates, licenses and CI jobs to your repository
    Add(add::Command),

    #[command(subcommand)]
    /// List what can be added
    List(list::Command),

    #[command(subcommand)]
    /// Read a template before adding it
    Preview(preview::Command),
}

impl Command {
    pub fn run(&self) -> anyhow::Result<()> {
        match self {
            Self::Add(cmd) => {
                let result = cmd.execute();
                if journal::dry_run() {
                    println!("Dry run: nothing was changed.");
                } else if journal::has_changes() && file::find_repo_root().is_ok() {
                    println!("To take this back: gitcraft undo");
                }
                result
            }
            Self::Undo => journal::undo(),
            // Needs the whole command tree, so `main` handles it
            Self::Completions { .. } => unreachable!(),
            Self::List(cmd) => cmd.execute(),
            Self::Preview(cmd) => cmd.execute(),
        }
    }
}
