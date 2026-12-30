use std::path::PathBuf;

use crate::commands::shared::{self, AddRequest, Kind};
use crate::utils::platform::Platform;

#[derive(clap::Args, Clone, Debug)]
pub struct AddArgs {
    /// Template names to add (e.g., rust, python, global/windows)
    #[arg(value_name = "TEMPLATE")]
    pub templates: Vec<String>,

    /// Directory to save the issue templates
    #[arg(long, value_name = "DIR")]
    pub dir: Option<PathBuf>,

    /// Force overwrite existing issue template files
    #[arg(long)]
    pub force: bool,

    /// Download all available templates
    #[arg(long)]
    pub all: bool,

    /// Output file names for the templates (in order of templates)
    #[arg(short='o', long, value_name = "OUTPUT", num_args = 1.., requires = "templates")]
    pub output: Vec<String>,

    /// GitHub or GitLab (worked out from your repository if not given)
    #[arg(long, value_enum)]
    pub platform: Option<Platform>,
}

impl super::Runnable for AddArgs {
    fn run(&self) -> anyhow::Result<()> {
        shared::add(AddRequest {
            kind: Kind::Issue,
            platform: self.platform,
            templates: &self.templates,
            output: &self.output,
            dir: self.dir.as_ref(),
            force: self.force,
            all: self.all,
        })
    }
}
