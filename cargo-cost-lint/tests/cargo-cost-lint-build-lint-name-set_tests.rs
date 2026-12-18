//! Boundary behaviour of `lint_name_set::build_lint_name_set`
//! (`cargo-cost-lint/src/lint_name_set.rs`), issue #1188.

#[path = "../src/lint_name_set.rs"]
#[allow(dead_code)]
mod lint_name_set;

use lint_name_set::build_lint_name_set;

#[test]
fn build_lint_name_set_boundary_empty_slice_returns_empty_set() {
    let set = build_lint_name_set(&[]);
    assert_eq!(set.len(), 0);
    assert!(set.is_empty());
    assert!(!set.contains(""));
    assert!(!set.contains("soroban_storage_in_loop"));
}

#[test]
fn build_lint_name_set_representative_non_boundary_inputs() {
    let set = build_lint_name_set(&["soroban_storage_in_loop", "redundant_env_clone"]);
    assert_eq!(set.len(), 2);
    assert!(!set.is_empty());
    assert!(set.contains("soroban_storage_in_loop"));
    assert!(set.contains("redundant_env_clone"));
    assert!(!set.contains("other_lint"));

    let with_empty = build_lint_name_set(&[""]);
    assert_eq!(with_empty.len(), 1);
    assert!(with_empty.contains(""));
    assert!(!with_empty.contains("soroban_storage_in_loop"));
}

