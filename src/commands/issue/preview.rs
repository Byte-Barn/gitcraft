use crate::commands::shared::{self, Kind};
use crate::utils::platform::Platform;
use crate::utils::pretty_print;

#[derive(clap::Args, Debug, Clone)]
pub struct PreviewArgs {
    pub templates: Vec<String>,

    /// Disable colored output
    #[arg(long = "no-color")]
    pub no_color: bool,

    /// Which version to show (worked out from your repository if not given)
    #[arg(long, value_enum)]
    pub platform: Option<Platform>,
}

impl super::Runnable for PreviewArgs {
    fn run(&self) -> anyhow::Result<()> {
        if self.templates.is_empty() {
            return Err(anyhow::anyhow!(
                "No issue template specified. Pass template names as arguments."
            ));
        }

        let (platform, why) = Platform::detect(self.platform);
        eprintln!("Platform: {} ({})", platform.name(), why);
        let files = shared::available(Kind::Issue, platform)?;

        for template_name in &self.templates {
            let (file_name, content) = shared::fetch(Kind::Issue, platform, template_name, &files)?;
            print_template(template_name, &file_name, &content, self.no_color);
        }

        Ok(())
    }
}

fn print_template(_template: &str, file_name: &str, content: &str, no_color: bool) {
    if no_color {
        println!("{}", content);
    } else {
        let extension = file_name.rsplit('.').next().unwrap_or("");
        pretty_print::print_highlighted(extension, content);
    }
}
