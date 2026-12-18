//! Boundary behaviour of `LintNameSet::contains`
//! (`cargo-cost-lint/src/lint_name_set.rs`), issue #1185.

#[path = "../src/lint_name_set.rs"]
#[allow(dead_code)]
mod lint_name_set;

use lint_name_set::build_lint_name_set;

#[test]
fn contains_boundary_empty_string_returns_false() {
    let empty_set = build_lint_name_set(&[]);
    assert!(!empty_set.contains(""));

    let populated_set = build_lint_name_set(&["soroban_storage_in_loop", "redundant_env_clone"]);
    assert!(!populated_set.contains(""));
}

#[test]
fn contains_representative_non_boundary_inputs() {
    let set = build_lint_name_set(&[
        "soroban_storage_in_loop",
        "redundant_env_clone",
        "map_insert_in_loop",
    ]);

    assert!(set.contains("soroban_storage_in_loop"));
    assert!(set.contains("redundant_env_clone"));
    assert!(set.contains("map_insert_in_loop"));
    assert!(!set.contains("unknown_lint"));
    assert!(!set.contains("SOROBAN_STORAGE_IN_LOOP"));
}

