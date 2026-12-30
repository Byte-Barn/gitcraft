use anyhow::Result;

use crate::utils::platform::Platform;
use crate::utils::pretty_print;

#[derive(clap::Args, Debug, Clone)]
pub struct PreviewArgs {
    /// Templates or groups, e.g. `ruff`, `python/test/pytest`
    #[arg(value_name = "TEMPLATE", required = true)]
    pub templates: Vec<String>,

    /// Which version to show (worked out from your repository if not given)
    #[arg(long, value_enum)]
    pub platform: Option<Platform>,

    /// Disable colored output
    #[arg(long = "no-color")]
    pub no_color: bool,
}

impl super::Runnable for PreviewArgs {
    fn run(&self) -> Result<()> {
        let (platform, why) = Platform::detect(self.platform);
        // On stderr, so that the template itself can be piped into a file
        eprintln!("Platform: {} ({})", platform.name(), why);
        let templates = super::resolve(&self.templates, &super::all_templates()?)?;

        for content in super::fetch_all(&templates, platform)? {
            if self.no_color {
                println!("{}", content);
            } else {
                pretty_print::print_highlighted("yml", &content);
            }
        }
        Ok(())
    }
}
