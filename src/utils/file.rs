use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use colored::*;

use crate::utils::journal;

/// Save content to a file with path resolution middleware
pub fn save_file(content: &str, filepath: &Path, force: bool) -> Result<()> {
    let resolved_path = resolve_output_path(filepath)?;

    // Outside the platform's folders, the directory must already exist
    if !is_repo_path(filepath) {
        if let Some(parent) = resolved_path.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                return Err(anyhow::anyhow!(
                    "Directory '{}/' does not exist. \nPlease run this command from within a git repository or create the missing dir.",
                    parent.display()
                ));
            }
        }
    }

    // Display the resolved path relative to the repo root or current directory
    let display_path = if let Ok(repo_root) = find_repo_root() {
        match resolved_path.strip_prefix(&repo_root) {
            Ok(rel_path) => rel_path.display().to_string(),
            Err(_) => resolved_path.display().to_string(),
        }
    } else if let Ok(current_dir) = std::env::current_dir() {
        match resolved_path.strip_prefix(&current_dir) {
            Ok(rel_path) => rel_path.display().to_string(),
            Err(_) => resolved_path.display().to_string(),
        }
    } else {
        resolved_path.display().to_string()
    };

    if resolved_path.exists() && !force {
        return Err(anyhow::anyhow!(
            "File '{}' already exists. Use --force to overwrite.",
            display_path
        ));
    }

    if journal::dry_run() {
        let verb = if resolved_path.exists() { "overwrite" } else { "add" };
        println!("Would {} {}", verb, display_path);
    } else {
        journal::write(&resolved_path, content)?;
        println!("{} {} - has been added.", "✓".green(), display_path);
    }
    Ok(())
}

/// Append content (including multi-line) to a file with path resolution middleware
/// By default, appends at the end of the file. If `line_position` is Some(line_num), inserts at the specified line.
pub fn append_file(content: &str, filepath: &Path, line_position: Option<usize>) -> Result<()> {
    let resolved_path = resolve_output_path(filepath)?;

    // If the file doesn't exist, redirect to save_file to handle creation and directory checks
    if !resolved_path.exists() {
        return save_file(content, filepath, false);
    }

    let mut existing = fs::read_to_string(&resolved_path)?;
    match line_position {
        None => existing.push_str(content),
        Some(line_num) => {
            let mut lines: Vec<&str> = existing.lines().collect();
            let insert_pos = line_num.min(lines.len());
            for (i, line) in content.lines().enumerate() {
                lines.insert(insert_pos + i, line);
            }
            existing = lines.join("\n");
        }
    }

    if journal::dry_run() {
        println!("Would append to {}", resolved_path.display());
        return Ok(());
    }
    journal::write(&resolved_path, &existing)
}

/// Paths that belong to the hosting platform and are relative to the repo root
fn is_repo_path(filepath: &Path) -> bool {
    [".github", ".gitlab", ".gitlab-ci.yml"]
        .iter()
        .any(|p| filepath.starts_with(p))
}

/// Middleware function to resolve the output path
/// Platform paths are placed under the repository root
pub fn resolve_output_path(filepath: &Path) -> Result<PathBuf> {
    if is_repo_path(filepath) {
        // Find repository root by looking for .git directory
        let repo_root = find_repo_root()?;
        Ok(repo_root.join(filepath))
    } else {
        Ok(filepath.to_path_buf())
    }
}

/// Find the repository root by traversing up the directory tree
pub fn find_repo_root() -> Result<PathBuf> {
    let mut current_dir = std::env::current_dir()?;

    loop {
        if current_dir.join(".git").exists() {
            return Ok(current_dir);
        }

        match current_dir.parent() {
            Some(parent) => current_dir = parent.to_path_buf(),
            None => {
                return Err(anyhow::anyhow!(
                    "Not in a git repository.\nPlease specify an output directory using `--dir` or run from within a git repository."
                ));
            }
        }
    }
}
