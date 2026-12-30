//! `gitcraft ... ci` for GitHub and GitLab. Templates are served from this checkout,
//! so the tests cover the files in the branch and need no network.
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::OnceLock;
use std::thread;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

use crate::common::test_utils::{assert_file_contains, create_git_repo, setup_test_env};

fn templates_url() -> &'static str {
    static URL: OnceLock<String> = OnceLock::new();
    URL.get_or_init(|| {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let root = root.clone();
                thread::spawn(move || {
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut request = String::new();
                    reader.read_line(&mut request).unwrap();
                    let mut header = String::new();
                    while reader.read_line(&mut header).unwrap() > 2 {
                        header.clear();
                    }
                    let path = request.split(' ').nth(1).unwrap_or("/");
                    let (status, body) = match fs::read(root.join(path.trim_start_matches('/'))) {
                        Ok(body) => ("200 OK", body),
                        Err(_) => ("404 Not Found", Vec::new()),
                    };
                    let mut stream = stream;
                    let _ = write!(
                        stream,
                        "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        status,
                        body.len()
                    );
                    let _ = stream.write_all(&body);
                });
            }
        });
        url
    })
}

pub(crate) fn repo(origin: &str) -> TempDir {
    let dir = setup_test_env();
    create_git_repo(&dir.path().to_path_buf());
    std::process::Command::new("git")
        .args(["remote", "add", "origin", origin])
        .current_dir(dir.path())
        .output()
        .unwrap();
    dir
}

pub(crate) fn gitcraft(dir: &TempDir, args: &[&str]) -> assert_cmd::assert::Assert {
    Command::cargo_bin("gitcraft")
        .unwrap()
        .current_dir(dir.path())
        .env("GITCRAFT_TEMPLATES_URL", templates_url())
        .args(args)
        .assert()
}

pub(crate) const GITHUB: &str = "git@github.com:me/app.git";
pub(crate) const GITLAB: &str = "git@gitlab.com:me/app.git";

#[test]
fn github_repo_gets_a_workflow_that_watches_itself() {
    let dir = repo(GITHUB);
    gitcraft(&dir, &["add", "ci", "ruff"])
        .success()
        .stdout(predicate::str::contains("GitHub"));

    let file = dir.path().join(".github/workflows/lint-ruff.yml");
    assert_file_contains(&file, "'.github/workflows/lint-ruff.yml'");
    assert!(!dir.path().join(".gitlab-ci.yml").exists());
}

#[test]
fn gitlab_repo_gets_jobs_and_an_include_for_each() {
    let dir = repo(GITLAB);
    gitcraft(&dir, &["add", "ci", "lint/ruff", "pytest"])
        .success()
        .stdout(predicate::str::contains("GitLab"));

    assert_file_contains(&dir.path().join(".gitlab/ci/lint-ruff.yml"), "lint-ruff:");
    assert_eq!(
        fs::read_to_string(dir.path().join(".gitlab-ci.yml")).unwrap(),
        "include:\n  - local: .gitlab/ci/lint-ruff.yml\n  - local: .gitlab/ci/test-pytest.yml\n"
    );
}

#[test]
fn an_existing_pipeline_keeps_everything_in_it() {
    let dir = repo(GITLAB);
    let pipeline = dir.path().join(".gitlab-ci.yml");
    fs::write(
        &pipeline,
        "# mine\ninclude:\n- template: Auto.gitlab-ci.yml\n\njob:\n  script: [echo]\n",
    )
    .unwrap();

    gitcraft(&dir, &["add", "ci", "ruff"]).success();
    gitcraft(&dir, &["add", "ci", "ruff", "--force"]).success();

    assert_eq!(
        fs::read_to_string(&pipeline).unwrap(),
        "# mine\ninclude:\n- local: .gitlab/ci/lint-ruff.yml\n- template: Auto.gitlab-ci.yml\n\njob:\n  script: [echo]\n"
    );
}

#[test]
fn an_include_that_cannot_be_edited_safely_is_left_alone() {
    let dir = repo(GITLAB);
    let pipeline = dir.path().join(".gitlab-ci.yml");
    fs::write(&pipeline, "include: other.yml\n").unwrap();

    gitcraft(&dir, &["add", "ci", "ruff"])
        .success()
        .stdout(predicate::str::contains(
            "- local: .gitlab/ci/lint-ruff.yml",
        ));
    assert_eq!(
        fs::read_to_string(&pipeline).unwrap(),
        "include: other.yml\n"
    );
}

#[test]
fn platform_flag_beats_the_remote() {
    let dir = repo(GITHUB);
    gitcraft(&dir, &["add", "ci", "ruff", "--platform", "gitlab"]).success();
    assert!(dir.path().join(".gitlab/ci/lint-ruff.yml").exists());
}

#[test]
fn a_group_name_adds_the_whole_group() {
    let dir = repo(GITHUB);
    gitcraft(&dir, &["add", "ci", "typecheck"]).success();
    assert!(
        dir.path()
            .join(".github/workflows/typecheck-mypy.yml")
            .exists()
    );
    assert!(
        dir.path()
            .join(".github/workflows/typecheck-pyright.yml")
            .exists()
    );
}

#[test]
fn dry_run_changes_nothing() {
    let dir = repo(GITLAB);
    gitcraft(&dir, &["add", "ci", "ruff", "--dry-run"])
        .success()
        .stdout(predicate::str::contains("Would add"));
    assert!(!dir.path().join(".gitlab").exists());
    assert!(!dir.path().join(".gitlab-ci.yml").exists());
}

#[test]
fn a_group_fills_in_what_is_missing() {
    let dir = repo(GITHUB);
    gitcraft(&dir, &["add", "ci", "mypy"]).success();
    gitcraft(&dir, &["add", "ci", "typecheck"])
        .success()
        .stdout(predicate::str::contains("already there, unchanged"));
    assert!(
        dir.path()
            .join(".github/workflows/typecheck-pyright.yml")
            .exists()
    );
}

#[test]
fn an_edited_file_is_never_overwritten_without_force() {
    let dir = repo(GITHUB);
    gitcraft(&dir, &["add", "ci", "mypy"]).success();
    let mypy = dir.path().join(".github/workflows/typecheck-mypy.yml");
    fs::write(&mypy, "mine\n").unwrap();

    gitcraft(&dir, &["add", "ci", "typecheck"])
        .failure()
        .stderr(predicate::str::contains("Nothing was added"));
    assert_eq!(fs::read_to_string(&mypy).unwrap(), "mine\n");
    assert!(
        !dir.path()
            .join(".github/workflows/typecheck-pyright.yml")
            .exists()
    );

    gitcraft(&dir, &["add", "ci", "typecheck", "--dry-run"])
        .success()
        .stdout(predicate::str::contains("would need --force"));
}

#[test]
fn unclear_and_unknown_names_say_what_to_do() {
    let dir = repo(GITHUB);
    gitcraft(&dir, &["add", "ci", "black"])
        .failure()
        .stderr(predicate::str::contains(
            "python/format/black, python/lint/black",
        ));
    gitcraft(&dir, &["add", "ci", "nope"])
        .failure()
        .stderr(predicate::str::contains("gitcraft list ci"));
}

#[test]
fn every_template_exists_on_both_platforms() {
    for platform in ["github", "gitlab"] {
        let dir = repo(GITHUB);
        gitcraft(&dir, &["list", "ci", "--platform", platform])
            .success()
            .stdout(predicate::str::contains("pyright"));
        gitcraft(&dir, &["add", "ci", "python", "--platform", platform]).success();
        let folder = if platform == "github" {
            ".github/workflows"
        } else {
            ".gitlab/ci"
        };
        assert_eq!(fs::read_dir(dir.path().join(folder)).unwrap().count(), 30);
    }
}

#[test]
fn preview_shows_the_platform_version() {
    let dir = repo(GITLAB);
    gitcraft(&dir, &["preview", "ci", "ruff", "--no-color"])
        .success()
        .stdout(predicate::str::contains("image: python:3"));
}
