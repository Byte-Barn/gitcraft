//! Issue and merge request templates on GitLab, `--dry-run` and `undo`
use std::fs;

use predicates::prelude::*;

use super::ci_tests::{GITHUB, GITLAB, gitcraft, repo};
use crate::common::test_utils::assert_file_contains;

#[test]
fn gitlab_repo_gets_gitlab_issue_templates() {
    let dir = repo(GITLAB);
    gitcraft(&dir, &["add", "issue-template", "bug", "feature"]).success();

    let bug = dir.path().join(".gitlab/issue_templates/bug.md");
    assert_file_contains(&bug, "## Bug Category");
    assert_file_contains(&bug, "/label ~\"bug\"");
    assert!(!dir.path().join(".github").exists());
}

#[test]
fn gitlab_repo_gets_merge_request_templates() {
    let dir = repo(GITLAB);
    gitcraft(&dir, &["add", "mr", "default", "bugfix"]).success();

    let folder = dir.path().join(".gitlab/merge_request_templates");
    assert!(folder.join("Default.md").exists());
    assert!(folder.join("bugfix.md").exists());
}

#[test]
fn add_all_uses_every_template_for_the_platform() {
    let dir = repo(GITLAB);
    gitcraft(&dir, &["add", "issue", "--all"]).success();
    let folder = dir.path().join(".gitlab/issue_templates");
    assert_eq!(fs::read_dir(folder).unwrap().count(), 10);
}

#[test]
fn add_all_fills_gaps_and_keeps_edited_files() {
    let dir = repo(GITHUB);
    gitcraft(&dir, &["add", "issue", "bug", "feature"]).success();
    let bug = dir.path().join(".github/ISSUE_TEMPLATE/bug.yml");
    fs::write(&bug, "mine\n").unwrap();

    gitcraft(&dir, &["add", "issue", "--all"])
        .failure()
        .stdout(predicate::str::contains(
            "feature.yml - already there, unchanged",
        ))
        .stderr(predicate::str::contains("1 not added"));
    assert_eq!(fs::read_to_string(&bug).unwrap(), "mine\n");
    assert!(dir.path().join(".github/ISSUE_TEMPLATE/test.yml").exists());
}

#[test]
fn preview_issue_shows_the_platform_version() {
    let dir = repo(GITLAB);
    gitcraft(&dir, &["preview", "issue", "bug", "--no-color"])
        .success()
        .stdout(predicate::str::contains("## Bug Category"));
}

#[test]
fn an_unknown_template_lists_the_real_ones() {
    let dir = repo(GITHUB);
    gitcraft(&dir, &["add", "issue", "nope"])
        .failure()
        .stderr(predicate::str::contains("Not Found").and(predicate::str::contains("feature")));
}

#[test]
fn dry_run_writes_nothing_for_any_add() {
    let dir = repo(GITHUB);
    for args in [
        ["add", "issue", "bug", "--dry-run"],
        ["add", "pr", "default", "--dry-run"],
        ["add", "ci", "ruff", "--dry-run"],
    ] {
        gitcraft(&dir, &args)
            .success()
            .stdout(predicate::str::contains("Would add"));
    }
    assert!(!dir.path().join(".github").exists());
}

#[test]
fn undo_removes_new_files_and_restores_the_pipeline() {
    let dir = repo(GITLAB);
    let pipeline = dir.path().join(".gitlab-ci.yml");
    fs::write(&pipeline, "job:\n  script: [echo]\n").unwrap();

    gitcraft(&dir, &["add", "ci", "lint"])
        .success()
        .stdout(predicate::str::contains("gitcraft undo"));
    gitcraft(&dir, &["undo", "--dry-run"])
        .success()
        .stdout(predicate::str::contains("lint-ruff.yml - would be removed"));
    assert!(dir.path().join(".gitlab/ci/lint-ruff.yml").exists());

    gitcraft(&dir, &["undo"]).success();
    assert!(!dir.path().join(".gitlab").exists());
    assert_eq!(
        fs::read_to_string(&pipeline).unwrap(),
        "job:\n  script: [echo]\n"
    );
    gitcraft(&dir, &["undo"])
        .success()
        .stdout(predicate::str::contains("Nothing to undo"));
}

#[test]
fn undo_brings_back_what_force_replaced() {
    let dir = repo(GITHUB);
    let template = dir.path().join(".github/pull_request_template.md");
    fs::create_dir_all(template.parent().unwrap()).unwrap();
    fs::write(&template, "mine\n").unwrap();

    gitcraft(&dir, &["add", "pr", "default", "--force"]).success();
    gitcraft(&dir, &["undo"]).success();
    assert_eq!(fs::read_to_string(&template).unwrap(), "mine\n");
}

#[test]
fn undo_keeps_a_file_edited_since() {
    let dir = repo(GITHUB);
    gitcraft(&dir, &["add", "issue", "bug", "feature"]).success();
    let bug = dir.path().join(".github/ISSUE_TEMPLATE/bug.yml");
    fs::write(&bug, "edited\n").unwrap();

    gitcraft(&dir, &["undo"])
        .success()
        .stdout(predicate::str::contains("changed since"));
    assert_eq!(fs::read_to_string(&bug).unwrap(), "edited\n");
    assert!(
        !dir.path()
            .join(".github/ISSUE_TEMPLATE/feature.yml")
            .exists()
    );
}

#[test]
fn completions_cover_the_new_commands() {
    let dir = repo(GITHUB);
    gitcraft(&dir, &["completions", "bash"])
        .success()
        .stdout(predicate::str::contains("undo").and(predicate::str::contains("pr-template")));
}
