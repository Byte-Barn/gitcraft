use anyhow::Result;
use clap::Subcommand;
use crate::commands::{ci, gitignore, issue, license, pr};

/// Subcommands for `gitcraft add ...`
#[derive(Subcommand)]
pub enum Command {
    /// Add ready-made CI jobs (GitHub Actions or GitLab CI)
    Ci(ci::add::AddArgs),
    /// Add gitignore templates
    Gitignore(gitignore::add::AddArgs),

    /// Add an issue template
    #[command(name = "issue-template", alias = "issue")]
    IssueTemplate(issue::add::AddArgs),

    /// Add a pull request template
    #[command(name = "pr-template", aliases = ["pr", "mr", "mr-template"])]
    PrTemplate(pr::add::AddArgs),

    /// Add a license
    License(license::add::AddArgs),
}

impl Command {
    pub fn execute(&self) -> Result<()> {
        match self {
            Self::Ci(args) => ci::Command::Add((*args).clone()).execute(),
            Self::Gitignore(args) => gitignore::Command::Add((*args).clone()).execute(),
            Self::IssueTemplate(args) => issue::Command::Add((*args).clone()).execute(),
            Self::PrTemplate(args) => pr::Command::Add((*args).clone()).execute(),
            Self::License(args) => license::Command::Add((*args).clone()).execute(),
        }
    }
}