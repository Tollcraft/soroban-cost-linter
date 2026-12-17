//! Boundary behaviour for lint-flag generation from `BudgetConfig`, issue #1181.
//!
//! Issue premise correction: `BudgetConfig::to_lint_flags` was removed from
//! `cargo-cost-lint/src/config.rs` in commit `2e1d921` (#753) and superseded
//! by `build_effective_lint_flags` in `cargo-cost-lint/src/main.rs`.
//! Per the issue guidelines ("Keep production code unchanged unless the test
//! reveals a defect"), `to_lint_flags` is NOT re-introduced. Instead, this
//! suite pins:
//! 1. That `to_lint_flags` remains absent from `src/config.rs` and
//!    `build_effective_lint_flags` remains the canonical entry point in
//!    `src/main.rs`.
//! 2. The boundary case (empty `budget.toml` / empty `[lints]` table produces
//!    no lint flags) via the `cargo-cost-lint` binary.
//! 3. A representative non-boundary `budget.toml` (`allow`, `warn`, `deny`
//!    overrides) producing the expected `-A`/`-W`/`-D` rustc flags.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn workspace_dir() -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop();
    path
}

fn fixture_copy(budget: Option<&str>) -> tempfile::TempDir {
    let src = workspace_dir().join("test_fixtures").join("smoke_test");
    let dir = tempfile::tempdir().expect("failed to create temp dir");
    fs::create_dir_all(dir.path().join("src")).expect("failed to create src dir");
    fs::copy(src.join("Cargo.toml"), dir.path().join("Cargo.toml"))
        .expect("failed to copy Cargo.toml");
    fs::copy(src.join("src/lib.rs"), dir.path().join("src/lib.rs"))
        .expect("failed to copy src/lib.rs");
    if let Some(budget) = budget {
        fs::write(dir.path().join("budget.toml"), budget).expect("failed to write budget.toml");
    }
    dir
}

/// Runs `cargo-cost-lint --verbose --no-cache` with an empty `PATH` and no
/// inherited `DYLINT_RUSTFLAGS` so `[verbose] DYLINT_RUSTFLAGS: ...` reflects
/// only the flags produced from `budget.toml`.
fn verbose_rustflags_line(cwd: &Path) -> String {
    let empty_path = tempfile::tempdir().expect("failed to create empty PATH dir");
    let output = Command::new(env!("CARGO_BIN_EXE_cargo-cost-lint"))
        .arg("--verbose")
        .arg("--no-cache")
        .current_dir(cwd)
        .env("CARGO_TARGET_DIR", cwd.join("target"))
        .env("PATH", empty_path.path())
        .env_remove("DYLINT_RUSTFLAGS")
        .output()
        .expect("failed to execute cargo-cost-lint");

    let stderr = String::from_utf8(output.stderr).expect("stderr is not valid UTF-8");
    stderr
        .lines()
        .find(|line| line.starts_with("[verbose] DYLINT_RUSTFLAGS: "))
        .unwrap_or_else(|| panic!("no DYLINT_RUSTFLAGS line in stderr:\n{stderr}"))
        .to_string()
}

#[test]
fn config_rs_no_longer_defines_removed_to_lint_flags() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let config_src = fs::read_to_string(manifest_dir.join("src/config.rs"))
        .expect("failed to read src/config.rs");
    assert!(
        !config_src.contains("fn to_lint_flags"),
        "BudgetConfig::to_lint_flags was removed in #753 and superseded by build_effective_lint_flags"
    );

    let main_src =
        fs::read_to_string(manifest_dir.join("src/main.rs")).expect("failed to read src/main.rs");
    assert!(
        main_src.contains("pub fn build_effective_lint_flags("),
        "build_effective_lint_flags must remain the canonical lint-flag builder in src/main.rs"
    );
}

#[test]
fn boundary_empty_budget_config_produces_empty_lint_flags() {
    let empty_file = fixture_copy(Some(""));
    assert_eq!(
        verbose_rustflags_line(empty_file.path()),
        "[verbose] DYLINT_RUSTFLAGS: (empty)"
    );

    let empty_lints_table = fixture_copy(Some("[lints]\n"));
    assert_eq!(
        verbose_rustflags_line(empty_lints_table.path()),
        "[verbose] DYLINT_RUSTFLAGS: (empty)"
    );
}

#[test]
fn representative_budget_config_maps_allow_warn_deny_to_rustc_flags() {
    let dir = fixture_copy(Some(
        r#"[lints]
redundant_address_clone = "allow"
redundant_env_clone = "warn"
soroban_storage_in_loop = "deny"
"#,
    ));

    assert_eq!(
        verbose_rustflags_line(dir.path()),
        "[verbose] DYLINT_RUSTFLAGS: -A redundant_address_clone -W redundant_env_clone -D soroban_storage_in_loop"
    );
}
