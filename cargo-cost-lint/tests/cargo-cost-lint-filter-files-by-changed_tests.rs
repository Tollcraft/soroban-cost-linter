//! Boundary behaviour of `diff_files::filter_files_by_changed`
//! (`cargo-cost-lint/src/diff_files.rs`), issue #1184.

#[path = "../src/error.rs"]
#[allow(dead_code)]
mod error;

#[path = "../src/diff_files.rs"]
#[allow(dead_code)]
mod diff_files;

use std::path::Path;

use diff_files::filter_files_by_changed;

#[test]
fn filter_files_by_changed_boundary_empty_inputs_return_empty_vec() {
    let empty: Vec<String> = Vec::new();
    assert_eq!(
        filter_files_by_changed(&empty, &empty, Path::new("")),
        Vec::<String>::new()
    );

    let only_empty_str = vec![String::new()];
    assert_eq!(
        filter_files_by_changed(&only_empty_str, &empty, Path::new("")),
        Vec::<String>::new()
    );
    assert_eq!(
        filter_files_by_changed(&empty, &only_empty_str, Path::new("")),
        Vec::<String>::new()
    );
}

#[test]
fn filter_files_by_changed_empty_string_present_in_both_slices_matches() {
    let only_empty_str = vec![String::new()];
    assert_eq!(
        filter_files_by_changed(&only_empty_str, &only_empty_str, Path::new("")),
        vec![String::new()]
    );
}

#[test]
fn filter_files_by_changed_representative_non_boundary_inputs() {
    let root = Path::new("/workspace");
    let files = vec![
        "contracts/token/src/lib.rs".to_string(),
        "/workspace/contracts/vault/src/storage.rs".to_string(),
        "contracts/other/src/lib.rs".to_string(),
    ];
    let changed = vec![
        "contracts/token/src/lib.rs".to_string(),
        "contracts/vault/src/storage.rs".to_string(),
    ];

    let filtered = filter_files_by_changed(&files, &changed, root);
    assert_eq!(
        filtered,
        vec![
            "contracts/token/src/lib.rs".to_string(),
            "/workspace/contracts/vault/src/storage.rs".to_string(),
        ]
    );
}

