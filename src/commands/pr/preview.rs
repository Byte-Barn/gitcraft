use crate::commands::shared::{self, Kind};
use crate::utils::platform::Platform;
use crate::utils::pretty_print;

#[derive(clap::Args, Debug, Clone)]
pub struct PreviewArgs {
    #[arg(help = "PR template names to preview")]
    pub args: Vec<String>,

    /// Disable colored output
    #[arg(long = "no-color")]
    pub no_color: bool,

    /// Which version to show (worked out from your repository if not given)
    #[arg(long, value_enum)]
    pub platform: Option<Platform>,
}

impl super::Runnable for PreviewArgs {
    fn run(&self) -> anyhow::Result<()> {
        if self.args.is_empty() {
            return Err(anyhow::anyhow!(
                "No PR template specified. Pass template names to preview."
            ));
        }

        let (platform, why) = Platform::detect(self.platform);
        eprintln!("Platform: {} ({})", platform.name(), why);
        let files = shared::available(Kind::Request, platform)?;

        for template_name in &self.args {
            let (file_name, content) = shared::fetch(Kind::Request, platform, template_name, &files)?;
            print_template(template_name, &file_name, &content, self.no_color);
        }

        Ok(())
    }
}

fn print_template(template: &str, file_name: &str, content: &str, no_color: bool) {
    println!("\n        === Preview: {} === \n", template);
    if no_color {
        println!("{}", content);
    } else {
        let extension = file_name.rsplit('.').next().unwrap_or("");
        pretty_print::print_highlighted(extension, content);
    }
}
