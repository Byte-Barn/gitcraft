use std::path::Path;
use std::process::Command;

#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Github,
    Gitlab,
}

impl Platform {
    pub fn name(self) -> &'static str {
        match self {
            Platform::Github => "GitHub",
            Platform::Gitlab => "GitLab",
        }
    }

    /// Use `choice` if given, otherwise work it out from the repository.
    /// Returns the platform and the reason, to show to the user.
    pub fn detect(choice: Option<Platform>) -> (Platform, &'static str) {
        if let Some(platform) = choice {
            return (platform, "from --platform");
        }

        if let Some(platform) = origin_url().as_deref().and_then(from_remote_url) {
            return (platform, "from your origin remote");
        }

        let root = super::file::find_repo_root().unwrap_or_else(|_| ".".into());
        if has(&root, ".gitlab-ci.yml") || has(&root, ".gitlab") {
            (Platform::Gitlab, "found GitLab files here")
        } else if has(&root, ".github") {
            (Platform::Github, "found .github here")
        } else {
            (Platform::Github, "default; use --platform gitlab to change")
        }
    }
}

fn has(root: &Path, name: &str) -> bool {
    root.join(name).exists()
}

fn origin_url() -> Option<String> {
    let output = Command::new("git")
        .args(["remote", "get-url", "origin"])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Read the platform from the host of a remote URL (https or ssh form).
/// Self-hosted GitLab is recognised when "gitlab" is part of the host name.
fn from_remote_url(url: &str) -> Option<Platform> {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split('/').next()?;
    let host = authority
        .rsplit('@')
        .next()?
        .split(':')
        .next()?
        .to_lowercase();

    if host.contains("gitlab") {
        Some(Platform::Gitlab)
    } else if host.contains("github") {
        Some(Platform::Github)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_platform_from_the_host() {
        for url in [
            "git@gitlab.com:group/project.git",
            "https://gitlab.example.org/group/project",
            "ssh://git@gitlab.com:2222/group/project.git",
        ] {
            assert_eq!(from_remote_url(url), Some(Platform::Gitlab), "{url}");
        }
        assert_eq!(
            from_remote_url("git@github.com:me/gitlab-tools.git"),
            Some(Platform::Github)
        );
        assert_eq!(from_remote_url("https://codeberg.org/me/repo"), None);
    }
}
