//! What issue templates and pull/merge request templates have in common.
use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow};

use crate::utils::manifest_navigator::ManifestNavigator;
use crate::utils::platform::Platform;
use crate::utils::remote::Fetcher;
use crate::utils::{file, progress, templates};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Issue,
    Request,
}

impl Kind {
    fn label(self, platform: Platform) -> &'static str {
        match (self, platform) {
            (Kind::Issue, _) => "issue",
            (Kind::Request, Platform::Github) => "pull request",
            (Kind::Request, Platform::Gitlab) => "merge request",
        }
    }

    /// The folder templates are downloaded from
    fn source(self, platform: Platform) -> &'static str {
        match (self, platform) {
            (Kind::Issue, Platform::Github) => "issue-templates",
            (Kind::Issue, Platform::Gitlab) => "gitlab-issue-templates",
            // Both platforms use Markdown for these
            (Kind::Request, _) => "pr-templates",
        }
    }

    pub fn folder(self, platform: Platform) -> &'static str {
        match (self, platform) {
            (Kind::Issue, Platform::Github) => ".github/ISSUE_TEMPLATE",
            (Kind::Issue, Platform::Gitlab) => ".gitlab/issue_templates",
            (Kind::Request, Platform::Github) => ".github/PULL_REQUEST_TEMPLATE",
            (Kind::Request, Platform::Gitlab) => ".gitlab/merge_request_templates",
        }
    }

    /// Where a template is saved when the user gives no name or folder
    fn destination(self, platform: Platform, file_name: &str) -> PathBuf {
        match (self, platform, file_name) {
            (Kind::Request, Platform::Github, "pull_request_template.md") => {
                Path::new(".github").join(file_name)
            }
            _ => Path::new(self.folder(platform)).join(file_name),
        }
    }

    fn default_name(self, platform: Platform, file: &str) -> String {
        match (self, platform, file) {
            (Kind::Request, Platform::Github, "default.md") => "pull_request_template.md".into(),
            (Kind::Request, Platform::Gitlab, "default.md") => "Default.md".into(),
            _ => file.to_string(),
        }
    }
}

/// The templates on offer, as file names such as `bug.yml`, from the manifest
pub fn available(kind: Kind, platform: Platform) -> Result<Vec<String>> {
    let url = format!(
        "{}/{}/manifest.yml",
        templates::base_url(),
        kind.source(platform)
    );
    let mut names: Vec<String> = ManifestNavigator::new(&url)?
        .list_entries()?
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    names.sort();
    Ok(names)
}

/// Match `bug` or `bug.yml` against the manifest, which knows the extension
fn find<'a>(name: &str, files: &'a [String], label: &str) -> Result<&'a str> {
    let stem = |f: &str| {
        Path::new(f)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
    };
    files
        .iter()
        .find(|f| *f == name || stem(f).as_deref() == Some(name))
        .map(String::as_str)
        .ok_or_else(|| {
            let names: Vec<String> = files.iter().filter_map(|f| stem(f)).collect();
            anyhow!(
                "Not Found: {} template '{}' not found. Available: {}",
                label,
                name,
                names.join(", ")
            )
        })
}

/// Download one template; returns its file name and content
pub fn fetch(
    kind: Kind,
    platform: Platform,
    name: &str,
    files: &[String],
) -> Result<(String, String)> {
    let file_name = find(name, files, kind.label(platform))?;
    let url = format!(
        "{}/{}/{}",
        templates::base_url(),
        kind.source(platform),
        file_name
    );
    let pb = progress::spinner(&format!(
        "Downloading {} template: {}",
        kind.label(platform),
        name
    ));
    let content = Fetcher::new().fetch_content(&url);
    pb.finish_and_clear();
    Ok((file_name.to_string(), content?))
}

pub struct AddRequest<'a> {
    pub kind: Kind,
    pub platform: Option<Platform>,
    pub templates: &'a [String],
    pub output: &'a [String],
    pub dir: Option<&'a PathBuf>,
    pub force: bool,
    pub all: bool,
}

pub fn add(request: AddRequest) -> Result<()> {
    let AddRequest { kind, .. } = request;
    if !request.all && request.templates.is_empty() {
        let label = match kind {
            Kind::Issue => "issue",
            Kind::Request => "pull request",
        };
        return Err(anyhow!(
            "No {} template specified. Use `--all` or pass template names.",
            label
        ));
    }
    if !request.output.is_empty() && request.output.len() != request.templates.len() {
        return Err(anyhow!(
            "The number of templates and output file names must match."
        ));
    }

    let (platform, why) = Platform::detect(request.platform);
    println!("Platform: {} ({})", platform.name(), why);

    let files = available(kind, platform)?;
    let wanted = if request.all {
        files.clone()
    } else {
        request.templates.to_vec()
    };

    let mut problems = Vec::new();
    for (i, name) in wanted.iter().enumerate() {
        let (file_name, content) = fetch(kind, platform, name, &files)?;
        let file_name = match request.output.get(i) {
            // Keep the template's extension unless the user gave one
            Some(output) if Path::new(output).extension().is_none() => {
                let extension = Path::new(&file_name).extension().unwrap_or_default();
                format!("{}.{}", output, extension.to_string_lossy())
            }
            Some(output) => output.clone(),
            None => kind.default_name(platform, &file_name),
        };
        let destination = match request.dir {
            Some(dir) => dir.join(&file_name),
            None => kind.destination(platform, &file_name),
        };
        // When adding several, one that is already in place must not stop the rest
        let same = wanted.len() > 1
            && file::resolve_output_path(&destination)
                .ok()
                .and_then(|path| std::fs::read_to_string(path).ok())
                .is_some_and(|current| current == content);
        if same {
            println!("= {} - already there, unchanged", destination.display());
            continue;
        }
        match file::save_file(&content, &destination, request.force) {
            Ok(()) => {}
            // `--all` carries on and reports at the end
            Err(e) if request.all => problems.push(e.to_string()),
            Err(e) => return Err(e),
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(anyhow!(
            "{} not added:\n{}",
            problems.len(),
            problems.join("\n")
        ))
    }
}
