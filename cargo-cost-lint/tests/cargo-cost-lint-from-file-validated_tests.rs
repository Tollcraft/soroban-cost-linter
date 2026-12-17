//! Boundary behaviour of `BudgetConfig::from_file_validated`
//! (`cargo-cost-lint/src/config.rs:28`), issue #1180.
//!
//! Pins the contract for empty-path boundary inputs (returning
//! `Err(LinterError::Other(_))` with a read-failure message) alongside
//! representative valid and invalid `budget.toml` inputs.

#[path = "../src/error.rs"]
#[allow(dead_code)]
mod error;

#[path = "../src/config.rs"]
#[allow(dead_code)]
mod config;

use std::fs;
use std::path::Path;

use config::BudgetConfig;
use error::LinterError;
use tempfile::tempdir;

const KNOWN_LINTS: &[&str] = &[
    "soroban_storage_in_loop",
    "redundant_env_clone",
    "redundant_address_clone",
];

#[test]
fn from_file_validated_boundary_empty_path_returns_err() {
    let err_with_empty_lint = BudgetConfig::from_file_validated(Path::new(""), &[""])
        .expect_err("empty path must return Err");
    assert!(
        matches!(err_with_empty_lint, LinterError::Other(_)),
        "expected LinterError::Other, got: {err_with_empty_lint:?}"
    );
    let msg = err_with_empty_lint.to_string();
    assert!(
        msg.starts_with("Error: Failed to read : "),
        "unexpected error message for empty path: {msg}"
    );

    let err_with_empty_slice = BudgetConfig::from_file_validated(Path::new(""), &[])
        .expect_err("empty path with empty known_lints must return Err");
    assert!(
        matches!(err_with_empty_slice, LinterError::Other(_)),
        "expected LinterError::Other, got: {err_with_empty_slice:?}"
    );
    assert!(
        err_with_empty_slice
            .to_string()
            .starts_with("Error: Failed to read : "),
        "unexpected error message: {err_with_empty_slice}"
    );
}

#[test]
fn from_file_validated_representative_non_boundary_input() {
    let dir = tempdir().expect("failed to create temp dir");
    let path = dir.path().join("budget.toml");
    fs::write(
        &path,
        r#"[lints]
Soroban-Storage-In-Loop = "deny"
redundant_env_clone = "warn"
redundant_address_clone = "allow"
"#,
    )
    .expect("failed to write budget.toml");

    let cfg = BudgetConfig::from_file_validated(&path, KNOWN_LINTS)
        .expect("valid budget.toml should parse and validate");
    let lints = cfg.lints.expect("expected [lints] table to be populated");

    assert_eq!(lints.len(), 3);
    assert_eq!(
        lints.get("soroban_storage_in_loop").map(String::as_str),
        Some("deny")
    );
    assert_eq!(
        lints.get("redundant_env_clone").map(String::as_str),
        Some("warn")
    );
    assert_eq!(
        lints.get("redundant_address_clone").map(String::as_str),
        Some("allow")
    );
}

#[test]
fn from_file_validated_rejects_unknown_lint_and_invalid_level() {
    let dir = tempdir().expect("failed to create temp dir");

    let unknown_lint_path = dir.path().join("unknown_lint.toml");
    fs::write(&unknown_lint_path, "[lints]\nnonexistent_lint = \"deny\"\n")
        .expect("failed to write unknown_lint.toml");
    let err = BudgetConfig::from_file_validated(&unknown_lint_path, KNOWN_LINTS)
        .expect_err("unknown lint name must fail validation");
    assert!(
        err.to_string()
            .contains("Unknown lint name 'nonexistent_lint'"),
        "unexpected error: {err}"
    );

    let invalid_level_path = dir.path().join("invalid_level.toml");
    fs::write(
        &invalid_level_path,
        "[lints]\nsoroban_storage_in_loop = \"forbid\"\n",
    )
    .expect("failed to write invalid_level.toml");
    let err = BudgetConfig::from_file_validated(&invalid_level_path, KNOWN_LINTS)
        .expect_err("invalid lint level must fail validation");
    assert!(
        err.to_string().contains("Unknown lint level 'forbid'"),
        "unexpected error: {err}"
    );
}
