//! Boundary pins for `soroban_cost_lints::register_lints` (issues #1166, #1200).
//!
//! `register_lints` is the only place the lint store is populated: it receives a
//! fresh store, pushes every declared lint, then attaches one late pass per lint.
//! It takes a `&rustc_session::Session` and lives in a `cdylib`-only crate, so no
//! unit test inside this workspace can call it directly.
//!
//! It can still be exercised for real. `cargo-cost-lint` loads the built lint
//! library through the Dylint driver, which runs `register_lints` on a fresh
//! store before any pass sees the crate under test — so a lint that is declared
//! but never reaches the store, or a registration step that panics, shows up
//! here as a failed run rather than as a silently clean one. These tests drive
//! that path with the same fixture workspace `integration.rs` uses for its CLI
//! flags, and pin the two boundaries the function has:
//!
//! * a crate that triggers nothing, where the only thing that can go wrong is
//!   the registration step itself, and
//! * a crate that does trigger a lint, which proves the passes registered
//!   alongside the lints are attached and running.
//!
//! Issue #1200 asks for the same boundary pin against the real crate source
//! rather than the lint-data snapshot; these tests drive the built library
//! itself, so they cover both.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

/// Absolute path of the dependency-free fixture workspace.
fn fixture_source() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("flag_fixture_workspace")
}

/// A fresh copy of the fixture manifest in a temporary directory.
fn fixture_copy() -> tempfile::TempDir {
    let source = fixture_source();
    let dir = tempfile::tempdir().expect("failed to create fixture temp dir");
    fs::create_dir_all(dir.path().join("src")).expect("failed to create fixture src dir");
    fs::copy(source.join("Cargo.toml"), dir.path().join("Cargo.toml"))
        .expect("failed to copy fixture Cargo.toml");
    dir
}

/// Directory holding the built `soroban_cost_lints` library, building it once
/// per test binary.
fn lint_library_dir() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let mut lint_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        lint_dir.pop();
        lint_dir.push("soroban_cost_lints");
        let status = Command::new(env!("CARGO"))
            .arg("build")
            .current_dir(&lint_dir)
            .status()
            .expect("failed to build soroban_cost_lints");
        assert!(status.success(), "failed to build soroban_cost_lints");
        match std::env::var("CARGO_TARGET_DIR") {
            Ok(dir) => PathBuf::from(dir).join("debug"),
            Err(_) => {
                let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
                dir.pop();
                dir.join("target").join("debug")
            }
        }
    })
}

/// Runs the real binary in `cwd` with the lint library on its search path, so
/// the driver registers the lints before compiling the crate under test.
fn run_lint(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cargo-cost-lint"))
        .args(args)
        .current_dir(cwd)
        .env("DYLINT_LIBRARY_PATH", lint_library_dir())
        .env_remove("DYLINT_RUSTFLAGS")
        .output()
        .expect("failed to execute cargo-cost-lint")
}

/// Parsed JSON findings on `stdout`.
fn findings(stdout: &[u8]) -> Vec<serde_json::Value> {
    String::from_utf8_lossy(stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            serde_json::from_str(line)
                .unwrap_or_else(|e| panic!("stdout line is not a JSON finding: {e}: {line}"))
        })
        .collect()
}

/// Fails loudly if a run died inside the compiler rather than reporting.
fn assert_no_panic(output: &Output, label: &str) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("panicked"),
        "{label}: the driver panicked while registering lints:\n{stderr}"
    );
}

/// Boundary case: a crate that contains none of the patterns the registry
/// describes. Registration still has to complete, and the clean result has to
/// come from the passes running rather than from them being absent.
#[test]
fn register_lints_completes_on_a_crate_that_triggers_nothing() {
    let fixture = fixture_copy();
    fs::write(
        fixture.path().join("src").join("lib.rs"),
        "//! No Soroban anti-pattern here.\npub fn add(a: u32, b: u32) -> u32 {\n    a + b\n}\n",
    )
    .expect("failed to write the inert fixture source");

    let output = run_lint(fixture.path(), &["--format", "json", "--no-cache"]);
    assert_no_panic(&output, "inert crate");
    assert!(
        output.status.success(),
        "inert crate run failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        findings(&output.stdout).is_empty(),
        "an inert crate must produce no findings, got {:?}",
        findings(&output.stdout)
    );
}

/// Non-boundary case: the fixture carries one `blind_storage_write` finding per
/// file, so the store built by `register_lints` has to be populated and its
/// passes attached for those findings to exist at all.
#[test]
fn register_lints_attaches_passes_that_fire() {
    let fixture = fixture_copy();
    let src = fixture.path().join("src");
    let source = fixture_source();
    for file in ["lib.rs", "other.rs"] {
        fs::copy(source.join("src").join(file), src.join(file))
            .expect("failed to copy the finding-bearing fixture source");
    }

    let output = run_lint(fixture.path(), &["--format", "json", "--no-cache"]);
    assert_no_panic(&output, "finding crate");
    assert!(
        output.status.success(),
        "finding crate run failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let parsed = findings(&output.stdout);
    let names: Vec<&str> = parsed
        .iter()
        .filter_map(|finding| finding["name"].as_str())
        .collect();
    assert!(
        names.contains(&"blind_storage_write"),
        "registered passes produced no `blind_storage_write` finding, got {names:?}"
    );
}
