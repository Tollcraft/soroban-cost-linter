//! Boundary behaviour of `diff_files::get_changed_files`
//! (`cargo-cost-lint/src/diff_files.rs:15`), issue #1182.
//!
//! Pins:
//! - Boundary case: on a clean default branch (`HEAD == main`),
//!   `get_changed_files()` returns `Ok(vec![])`.
//! - Representative non-boundary case: on a feature branch with committed
//!   edits and additions relative to `main`, `get_changed_files()` returns
//!   the exact repository-relative paths of the changed files.
//! - Error boundary: outside a git repository, `get_changed_files()` returns
//!   an `Err`.

#[path = "../src/error.rs"]
#[allow(dead_code)]
mod error;

#[path = "../src/diff_files.rs"]
#[allow(dead_code)]
mod diff_files;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, MutexGuard};

use diff_files::get_changed_files;
use tempfile::tempdir;

static CWD_LOCK: Mutex<()> = Mutex::new(());

struct CwdGuard<'a> {
    original: PathBuf,
    _lock: MutexGuard<'a, ()>,
}

impl<'a> CwdGuard<'a> {
    fn enter(target: &Path) -> Self {
        let lock = CWD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let original = std::env::current_dir().expect("failed to get current_dir");
        std::env::set_current_dir(target).expect("failed to set current_dir");
        Self {
            original,
            _lock: lock,
        }
    }
}

impl Drop for CwdGuard<'_> {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.original);
    }
}

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .expect("failed to spawn git");
    assert!(
        output.status.success(),
        "git {:?} failed:\nstdout: {}\nstderr: {}",
        args,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn init_repo_with_main_commit(dir: &Path) {
    git(dir, &["init", "-b", "main"]);
    git(dir, &["config", "user.name", "Test User"]);
    git(dir, &["config", "user.email", "test@example.com"]);
    git(dir, &["config", "commit.gpgsign", "false"]);

    fs::create_dir_all(dir.join("src")).expect("failed to create src dir");
    fs::write(dir.join("README.md"), "# initial\n").expect("failed to write README.md");
    fs::write(dir.join("src/lib.rs"), "pub fn initial() {}\n").expect("failed to write src/lib.rs");

    git(dir, &["add", "."]);
    git(dir, &["commit", "-m", "initial commit"]);
}

#[test]
fn get_changed_files_boundary_clean_default_branch_returns_empty_vec() {
    let dir = tempdir().expect("failed to create temp dir");
    init_repo_with_main_commit(dir.path());

    let _guard = CwdGuard::enter(dir.path());
    let changed = get_changed_files().expect("clean main branch should return Ok(vec![])");
    assert!(
        changed.is_empty(),
        "expected no changed files on clean main, got: {changed:?}"
    );
}

#[test]
fn get_changed_files_representative_feature_branch_returns_changed_paths() {
    let dir = tempdir().expect("failed to create temp dir");
    init_repo_with_main_commit(dir.path());

    git(dir.path(), &["checkout", "-b", "feat/sample"]);
    fs::write(dir.path().join("README.md"), "# updated\n").expect("failed to update README.md");
    fs::write(dir.path().join("src/added.rs"), "pub fn added() {}\n")
        .expect("failed to write src/added.rs");
    git(dir.path(), &["add", "README.md", "src/added.rs"]);
    git(dir.path(), &["commit", "-m", "update readme and add file"]);

    let _guard = CwdGuard::enter(dir.path());
    let mut changed = get_changed_files().expect("feature branch should list changed files");
    changed.sort();
    assert_eq!(
        changed,
        vec!["README.md".to_string(), "src/added.rs".to_string()]
    );
}

#[test]
fn get_changed_files_outside_git_repo_returns_err() {
    let dir = tempdir().expect("failed to create temp dir");

    let _guard = CwdGuard::enter(dir.path());
    let err = get_changed_files().expect_err("non-git directory must return Err");
    assert!(
        err.to_string()
            .contains("Could not determine the default branch"),
        "unexpected error outside git repo: {err}"
    );
}
