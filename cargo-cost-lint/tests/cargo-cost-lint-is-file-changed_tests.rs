//! Boundary behaviour of `diff_files::is_file_changed`
//! (`cargo-cost-lint/src/diff_files.rs:127`), issue #1183.
//!
//! Boundary nuance:
//! - `is_file_changed("", &[], Path::new(""))` returns `false` (empty file,
//!   empty changed slice, empty root).
//! - `is_file_changed("", &["src/lib.rs".to_string()], Path::new(""))` returns
//!   `false`.
//! - When `changed` literally contains an empty string (`&[String::new()]`),
//!   both `file` and the entry normalise to `""`, so `is_file_changed` returns
//!   `true`. That current behaviour is pinned explicitly below without
//!   modifying production code.

#[path = "../src/error.rs"]
#[allow(dead_code)]
mod error;

#[path = "../src/diff_files.rs"]
#[allow(dead_code)]
mod diff_files;

use std::path::Path;

use diff_files::is_file_changed;

#[test]
fn is_file_changed_boundary_empty_inputs_return_false() {
    let empty_changed: Vec<String> = Vec::new();
    assert!(!is_file_changed("", &empty_changed, Path::new("")));

    let non_empty_changed = vec!["src/lib.rs".to_string()];
    assert!(!is_file_changed("", &non_empty_changed, Path::new("")));
}

#[test]
fn is_file_changed_empty_string_in_changed_list_matches_empty_file() {
    let changed_with_empty = vec![String::new()];
    assert!(is_file_changed("", &changed_with_empty, Path::new("")));
}

#[test]
fn is_file_changed_representative_non_boundary_inputs() {
    let root = Path::new("/workspace");
    let changed = vec![
        "contracts/token/src/lib.rs".to_string(),
        "contracts/vault/src/storage.rs".to_string(),
    ];

    // Exact relative path matches.
    assert!(is_file_changed(
        "contracts/token/src/lib.rs",
        &changed,
        root
    ));
    // Absolute path under root matches its relative entry.
    assert!(is_file_changed(
        "/workspace/contracts/vault/src/storage.rs",
        &changed,
        root
    ));
    // Backslash separators and intra-path `..` segments normalise before matching.
    assert!(is_file_changed(
        r"contracts\token\src\..\src\lib.rs",
        &changed,
        root
    ));
    // Same basename in a different package does not match.
    assert!(!is_file_changed(
        "contracts/other/src/lib.rs",
        &changed,
        root
    ));
}
