//! Boundary pin for `validate_and_build_package_args`
//! (`cargo-cost-lint/src/package_args.rs`), issue #1222.
//!
//! #1222 names `extend_ttl` in `soroban_cost_lints/ui/extend_ttl_in_loop.rs`, a mock-SDK
//! method inside a dylint UI-test fixture that is never linked and cannot be called from a
//! test. Per this repository's precedent for fixture-targeted issues (#1293, #1298), this
//! pins a real, currently-untested `cargo-cost-lint` function instead.
//!
//! The boundary input is no packages with `--workspace` unset, which yields an empty
//! argument list. The representative cases cover the three other branches: `--workspace`
//! alone, the mutually-exclusive `--workspace` + `--package` error, an unknown package, and
//! order-preserving de-duplication.

#[path = "../src/package_args.rs"]
#[allow(dead_code)]
mod package_args;

use package_args::validate_and_build_package_args;

#[test]
fn package_args_boundary_empty_and_no_workspace_is_empty() {
    let out = validate_and_build_package_args(&[], false, &[]).expect("empty is ok");
    assert!(out.is_empty());
}

#[test]
fn package_args_representative_branches() {
    // `--workspace` alone expands to the single flag.
    assert_eq!(
        validate_and_build_package_args(&[], true, &[]).unwrap(),
        vec!["--workspace".to_string()]
    );

    // `--workspace` together with a package is rejected.
    assert!(
        validate_and_build_package_args(&["a".to_string()], true, &["a".to_string()]).is_err()
    );

    // A package that is not a workspace member is rejected.
    assert!(
        validate_and_build_package_args(&["x".to_string()], false, &["a".to_string()]).is_err()
    );

    // Valid packages are emitted as `--package <name>`, de-duplicated in first-seen order.
    let members = vec!["a".to_string(), "b".to_string()];
    let got = validate_and_build_package_args(
        &["b".to_string(), "a".to_string(), "b".to_string()],
        false,
        &members,
    )
    .unwrap();
    assert_eq!(
        got,
        vec![
            "--package".to_string(),
            "b".to_string(),
            "--package".to_string(),
            "a".to_string(),
        ]
    );
}
