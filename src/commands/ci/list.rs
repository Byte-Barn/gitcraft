use anyhow::Result;
use colored::*;

use crate::utils::platform::Platform;
use crate::utils::progress;

#[derive(clap::Args, Clone, Debug)]
pub struct ListArgs {
    /// Which descriptions to show (worked out from your repository if not given)
    #[arg(long, value_enum)]
    pub platform: Option<Platform>,
}

impl super::Runnable for ListArgs {
    fn run(&self) -> Result<()> {
        let (platform, why) = Platform::detect(self.platform);
        println!("Platform: {} ({})", platform.name().bold(), why);

        let templates = super::all_templates()?;
        let pb = progress::spinner("Reading CI templates");
        let contents = super::fetch_all(&templates, platform);
        pb.finish_and_clear();

        let mut group = String::new();
        for (template, content) in templates.iter().zip(contents?) {
            let this_group = format!("{}/{}", template.language, template.category);
            if this_group != group {
                group = this_group;
                println!("\n{}", group.bold());
            }
            let description = content.lines().next().unwrap_or("").trim_start_matches('#');
            let description = description.trim();
            let description = description
                .split_once("Workflow:")
                .map_or(description, |(_, d)| d.trim());
            println!("  {} {:<20} {}", ">".green(), template.name, description);
        }

        println!(
            "\nAdd one with `gitcraft add ci <name>`, or a whole group with `gitcraft add ci lint`."
        );
        Ok(())
    }
}
