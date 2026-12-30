//! Every change gitcraft makes to the user's files goes through here, so that
//! `--dry-run` can describe it and `gitcraft undo` can take it back.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result};
use colored::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
struct Change {
    path: PathBuf,
    /// Content before, or None if the file did not exist
    before: Option<String>,
    /// Content gitcraft left behind, or None if it removed the file
    after: Option<String>,
    /// Folders created for this file, deepest first
    created_dirs: Vec<PathBuf>,
}

static DRY_RUN: AtomicBool = AtomicBool::new(false);
static CHANGES: Mutex<Vec<Change>> = Mutex::new(Vec::new());

pub fn set_dry_run(on: bool) {
    DRY_RUN.store(on, Ordering::Relaxed);
}

pub fn dry_run() -> bool {
    DRY_RUN.load(Ordering::Relaxed)
}

pub fn has_changes() -> bool {
    !CHANGES.lock().unwrap().is_empty()
}

/// Kept inside `.git`, so it is per repository and never committed
fn journal_file() -> Option<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--absolute-git-dir"])
        .output()
        .ok()?;
    output.status.success().then(|| {
        PathBuf::from(String::from_utf8_lossy(&output.stdout).trim()).join("gitcraft-undo.json")
    })
}

pub fn write(path: &Path, content: &str) -> Result<()> {
    if dry_run() {
        return Ok(());
    }
    let path = std::path::absolute(path)?;
    let before = read(&path)?;
    let created_dirs: Vec<PathBuf> = path
        .ancestors()
        .skip(1)
        .take_while(|dir| !dir.exists())
        .map(Path::to_path_buf)
        .collect();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, content).with_context(|| format!("Could not write {}", path.display()))?;
    record(Change {
        path,
        before,
        after: Some(content.to_string()),
        created_dirs,
    })
}

pub fn remove(path: &Path) -> Result<()> {
    if dry_run() || !path.exists() {
        return Ok(());
    }
    let path = std::path::absolute(path)?;
    let before = read(&path)?;
    fs::remove_file(&path)?;
    record(Change {
        path,
        before,
        after: None,
        created_dirs: Vec::new(),
    })
}

fn read(path: &Path) -> Result<Option<String>> {
    if !path.exists() {
        return Ok(None);
    }
    // Refuse to replace what could not be restored
    fs::read_to_string(path).map(Some).with_context(|| {
        format!(
            "{} is not a text file, so it was left alone",
            path.display()
        )
    })
}

/// The path as the user would type it from the repository root
fn here(path: &Path) -> String {
    let root = crate::utils::file::find_repo_root().ok();
    root.and_then(|root| path.strip_prefix(root.canonicalize().ok()?).ok())
        .unwrap_or(path)
        .display()
        .to_string()
}

fn record(change: Change) -> Result<()> {
    let mut changes = CHANGES.lock().unwrap();
    changes.push(change);
    if let Some(file) = journal_file() {
        fs::write(file, serde_json::to_string(&*changes)?)?;
    }
    Ok(())
}

/// Take back what the last `add` in this repository did. A file the user has
/// edited since is left as it is.
pub fn undo() -> Result<()> {
    let file = journal_file().context("`gitcraft undo` works inside a git repository.")?;
    if !file.exists() {
        println!("Nothing to undo in this repository.");
        return Ok(());
    }
    let changes: Vec<Change> =
        serde_json::from_str(&fs::read_to_string(&file)?).context("The undo record is damaged")?;

    let mut kept = Vec::new();
    // Printed at the end: a closed pipe must not stop the undo halfway
    let mut report = Vec::new();
    // What each file would contain so far; this lets a dry run follow several changes
    let mut now = std::collections::HashMap::new();

    for change in changes.into_iter().rev() {
        let current = match now.get(&change.path) {
            Some(content) => Clone::clone(content),
            None => read(&change.path)?,
        };
        let shown = here(&change.path);
        if current != change.after {
            report.push(format!(
                "{} {} - changed since, left as it is",
                "!".yellow(),
                shown
            ));
            kept.push(change);
            continue;
        }
        now.insert(change.path.clone(), change.before.clone());
        let verb = match (&change.before, dry_run()) {
            (Some(_), false) => "restored",
            (Some(_), true) => "would be restored",
            (None, false) => "removed",
            (None, true) => "would be removed",
        };
        if !dry_run() {
            match &change.before {
                Some(before) => fs::write(&change.path, before)?,
                None => fs::remove_file(&change.path)?,
            }
            for dir in &change.created_dirs {
                // Only succeeds while the folder is empty
                let _ = fs::remove_dir(dir);
            }
        }
        report.push(format!("{} {} - {}", "✓".green(), shown, verb));
    }

    if !dry_run() {
        if kept.is_empty() {
            fs::remove_file(file)?;
        } else {
            kept.reverse();
            fs::write(file, serde_json::to_string(&kept)?)?;
        }
    }
    println!("{}", report.join("\n"));
    Ok(())
}
