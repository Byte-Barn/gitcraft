use std::fs;
use std::path::PathBuf;

use anyhow::{Result, anyhow};
use colored::*;

use crate::utils::file;
use crate::utils::journal;
use crate::utils::platform::Platform;
use crate::utils::progress;

const GITLAB_CI: &str = ".gitlab-ci.yml";

#[derive(clap::Args, Debug, Clone)]
pub struct AddArgs {
    /// Templates or groups, e.g. `ruff`, `python/test/pytest`, `lint`
    #[arg(value_name = "TEMPLATE", required = true)]
    pub templates: Vec<String>,

    /// Where to add them (worked out from your repository if not given)
    #[arg(long, value_enum)]
    pub platform: Option<Platform>,

    /// Save the files in this directory instead (GitLab: .gitlab-ci.yml is not touched)
    #[arg(long, value_name = "DIR")]
    pub dir: Option<PathBuf>,

    /// Overwrite files that already exist
    #[arg(long)]
    pub force: bool,
}

impl super::Runnable for AddArgs {
    fn run(&self) -> Result<()> {
        let (platform, why) = Platform::detect(self.platform);
        println!("Platform: {} ({})", platform.name().bold(), why);

        let templates = super::resolve(&self.templates, &super::all_templates()?)?;

        let root = match &self.dir {
            Some(dir) => dir.clone(),
            None => match platform {
                Platform::Github => PathBuf::from(".github/workflows"),
                Platform::Gitlab => PathBuf::from(".gitlab/ci"),
            },
        };
        let paths: Vec<PathBuf> = templates.iter().map(|t| root.join(t.file_name())).collect();

        let base = match &self.dir {
            Some(_) => PathBuf::new(),
            None => file::find_repo_root()?,
        };

        let pb = progress::spinner("Downloading CI templates");
        let contents = super::fetch_all(&templates, platform);
        pb.finish_and_clear();
        let contents: Vec<String> = templates
            .iter()
            .zip(contents?)
            .map(|(template, content)| match platform {
                Platform::Github => point_at_itself(&content, &template.file_name()),
                Platform::Gitlab => content,
            })
            .collect();

        // Check everything first so that a problem never leaves half the files behind
        let current: Vec<Option<String>> = paths
            .iter()
            .map(|p| fs::read_to_string(base.join(p)).ok())
            .collect();
        let edited: Vec<String> = paths
            .iter()
            .zip(&current)
            .zip(&contents)
            .filter(|((_, old), new)| old.as_ref().is_some_and(|old| old != *new))
            .map(|((path, _), _)| path.display().to_string())
            .collect();
        if !edited.is_empty() && !self.force && !journal::dry_run() {
            return Err(anyhow!(
                "Nothing was added. These files exist and differ from the template: {}\nUse --force to overwrite them.",
                edited.join(", ")
            ));
        }

        for ((path, old), content) in paths.iter().zip(&current).zip(&contents) {
            let shown = path.display();
            match old {
                Some(old) if old == content => println!("= {} - already there, unchanged", shown),
                Some(_) if journal::dry_run() && !self.force => {
                    println!("! {} - differs; would need --force", shown)
                }
                Some(_) if journal::dry_run() => println!("Would overwrite {}", shown),
                None if journal::dry_run() => println!("Would add {}", shown),
                _ => file::save_file(content, path, self.force)?,
            }
        }

        if platform == Platform::Gitlab && self.dir.is_none() {
            include_in_pipeline(&base.join(GITLAB_CI), &paths)?;
        }
        Ok(())
    }
}

/// GitHub workflows watch their own file, so use the name they are saved under
fn point_at_itself(content: &str, file_name: &str) -> String {
    let own_path = regex::Regex::new(r"\.github/workflows/[\w-]+\.yml").expect("valid pattern");
    own_path
        .replace_all(content, format!(".github/workflows/{}", file_name))
        .into_owned()
}

/// GitLab only runs files that `.gitlab-ci.yml` includes. Add the missing lines
/// without rewriting anything the user already has there.
fn include_in_pipeline(pipeline: &PathBuf, paths: &[PathBuf]) -> Result<()> {
    let current = if pipeline.exists() {
        fs::read_to_string(pipeline)?
    } else {
        String::new()
    };

    let missing: Vec<String> = paths
        .iter()
        .map(|p| p.display().to_string())
        .filter(|p| !current.lines().any(|line| includes(line, p)))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }

    match with_includes(&current, &missing) {
        Some(updated) => {
            if journal::dry_run() {
                println!("Would include in {}: {}", GITLAB_CI, missing.join(", "));
            } else {
                journal::write(pipeline, &updated)?;
                println!(
                    "{} {} - now includes {}",
                    "✓".green(),
                    GITLAB_CI,
                    missing.join(", ")
                );
            }
        }
        None => {
            println!(
                "{} {} has an `include:` written in a form that was left untouched.\n  Add these to it:",
                "!".yellow(),
                GITLAB_CI
            );
            for path in missing {
                println!("    - local: {}", path);
            }
        }
    }
    Ok(())
}

fn includes(line: &str, path: &str) -> bool {
    let line = line.trim();
    !line.starts_with('#')
        && line
            .split([' ', '"', '\'', '[', ']', ','])
            .any(|word| word.trim_start_matches('/') == path)
}

/// The new `.gitlab-ci.yml` text, or None if it cannot be edited safely
fn with_includes(current: &str, paths: &[String]) -> Option<String> {
    let mut lines: Vec<String> = current.lines().map(str::to_string).collect();
    let items = |indent: &str| -> Vec<String> {
        paths
            .iter()
            .map(|p| format!("{}- local: {}", indent, p))
            .collect()
    };

    match lines.iter().position(|l| l.starts_with("include:")) {
        None => {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            lines.push("include:".to_string());
            lines.extend(items("  "));
        }
        Some(at) => {
            // Only a plain block list can be extended: `include:` then `- ...` lines
            let rest = lines[at]["include:".len()..].trim();
            if !(rest.is_empty() || rest.starts_with('#')) {
                return None;
            }
            let first = lines[at + 1..]
                .iter()
                .find(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))?;
            if !first.trim_start().starts_with("- ") {
                return None;
            }
            let indent = first[..first.len() - first.trim_start().len()].to_string();
            lines.splice(at + 1..at + 1, items(&indent));
        }
    }
    Some(lines.join("\n") + "\n")
}
