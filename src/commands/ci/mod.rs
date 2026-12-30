use std::thread;

use anyhow::{Result, anyhow};
use clap::Subcommand;

use crate::commands::base::Runnable;
use crate::utils::manifest_navigator::ManifestNavigator;
use crate::utils::platform::Platform;
use crate::utils::remote::Fetcher;
use crate::utils::templates;

pub mod add;
pub mod list;
pub mod preview;

#[derive(Subcommand)]
pub enum Command {
    /// Add one or more CI templates to the repository
    Add(add::AddArgs),
    /// List available CI templates
    List(list::ListArgs),
    /// Preview a CI template
    Preview(preview::PreviewArgs),
}

impl Command {
    pub fn execute(&self) -> Result<()> {
        match self {
            Command::Add(args) => args.run(),
            Command::List(args) => args.run(),
            Command::Preview(args) => args.run(),
        }
    }
}

/// A CI template, such as `python/lint/ruff`
#[derive(Clone, Debug)]
pub struct Template {
    pub language: String,
    pub category: String,
    pub name: String,
}

impl Template {
    pub fn id(&self) -> String {
        format!("{}/{}/{}", self.language, self.category, self.name)
    }

    /// File name in the user's repository
    pub fn file_name(&self) -> String {
        format!("{}-{}.yml", self.category, self.name)
    }

    pub fn url(&self, platform: Platform) -> String {
        let folder = match platform {
            Platform::Github => "ci-templates",
            Platform::Gitlab => "gitlab-ci-templates",
        };
        format!("{}/{}/{}.yml", templates::base_url(), folder, self.id())
    }
}

/// Every CI template there is, sorted by id
pub fn all_templates() -> Result<Vec<Template>> {
    let root = format!("{}/ci-templates", templates::base_url());
    let languages = ManifestNavigator::new(&format!("{}/manifest.yml", root))?.list_entries()?;

    let mut found = Vec::new();
    for language in languages {
        let url = format!("{}/{}/manifest.yml", root, language.name);
        for entry in ManifestNavigator::new(&url)?.list_entries()? {
            if let Some((category, file)) = entry.name.split_once('/') {
                found.push(Template {
                    language: language.name.clone(),
                    category: category.to_string(),
                    name: file.trim_end_matches(".yml").to_string(),
                });
            }
        }
    }
    found.sort_by_key(Template::id);
    Ok(found)
}

/// Turn what the user typed into templates. Accepts a full id (`python/lint/ruff`),
/// a whole group (`python/lint`, `lint`) or a short name that is unique (`ruff`).
pub fn resolve(queries: &[String], all: &[Template]) -> Result<Vec<Template>> {
    let mut picked: Vec<Template> = Vec::new();

    for query in queries {
        let q = query.trim_matches('/').trim_end_matches(".yml");
        let matching = |wanted: &dyn Fn(&Template) -> bool| -> Vec<&Template> {
            all.iter().filter(|t| wanted(t)).collect()
        };

        let mut found = matching(&|t| t.id() == q || format!("{}/{}", t.category, t.name) == q);
        if found.is_empty() {
            found = matching(&|t| {
                t.category == q || format!("{}/{}", t.language, t.category) == q || t.language == q
            });
        }
        if found.is_empty() {
            found = matching(&|t| t.name == q);
            if found.len() > 1 {
                let ids: Vec<String> = found.iter().map(|t| t.id()).collect();
                return Err(anyhow!(
                    "'{}' could mean several templates. Pick one: {}",
                    query,
                    ids.join(", ")
                ));
            }
        }
        if found.is_empty() {
            return Err(anyhow!(
                "No CI template called '{}'. Run `gitcraft list ci` to see them.",
                query
            ));
        }

        for template in found {
            if !picked.iter().any(|p| p.id() == template.id()) {
                picked.push(template.clone());
            }
        }
    }
    Ok(picked)
}

/// Download several templates at once, keeping their order
pub fn fetch_all(templates: &[Template], platform: Platform) -> Result<Vec<String>> {
    thread::scope(|scope| {
        let jobs: Vec<_> = templates
            .iter()
            .map(|t| scope.spawn(move || Fetcher::new().fetch_content(&t.url(platform))))
            .collect();
        jobs.into_iter()
            .map(|job| job.join().map_err(|_| anyhow!("Download failed"))?)
            .collect()
    })
}
