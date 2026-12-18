//! Boundary behaviour of `LintNameSet::len`
//! (`cargo-cost-lint/src/lint_name_set.rs`), issue #1186.

#[path = "../src/lint_name_set.rs"]
#[allow(dead_code)]
mod lint_name_set;

use lint_name_set::build_lint_name_set;

#[test]
fn len_boundary_empty_set_returns_zero() {
    let set = build_lint_name_set(&[]);
    assert_eq!(set.len(), 0);
    assert!(set.is_empty());
}

#[test]
fn len_representative_non_boundary_inputs() {
    let set = build_lint_name_set(&[
        "soroban_storage_in_loop",
        "redundant_env_clone",
        "map_insert_in_loop",
    ]);
    assert_eq!(set.len(), 3);
    assert!(!set.is_empty());

    let deduped = build_lint_name_set(&[
        "soroban_storage_in_loop",
        "soroban_storage_in_loop",
        "redundant_env_clone",
    ]);
    assert_eq!(deduped.len(), 2);
}

