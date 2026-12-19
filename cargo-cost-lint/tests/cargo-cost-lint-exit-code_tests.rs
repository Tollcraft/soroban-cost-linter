//! Boundary pin for `LinterError::exit_code` (`cargo-cost-lint/src/error.rs`), issue #1220.
//!
//! #1220 names `persistent` in `soroban_cost_lints/ui/extend_ttl_in_loop.rs`, which is a
//! method on a mock SDK type inside a dylint UI-test fixture. Those fixtures are compiled
//! only as compile-test input for the lint harness and are never linked into a crate, so the
//! method cannot be called from a unit or integration test. Following this repository's
//! established precedent for such fixture-targeted issues (PRs #1293 and #1298), this instead
//! pins the boundary behaviour of a real, currently-untested `cargo-cost-lint` function.
//!
//! `exit_code` maps an error variant to a process exit status: `Usage` is `2` (clap's
//! convention for a usage error), every other variant is `1`. The boundary input is an empty
//! message, which must not change the result — the variant alone decides the code.

#[path = "../src/error.rs"]
#[allow(dead_code)]
mod error;

use error::LinterError;

#[test]
fn exit_code_boundary_empty_message_depends_only_on_variant() {
    assert_eq!(LinterError::Usage(String::new()).exit_code(), 2);
    assert_eq!(LinterError::Other(String::new()).exit_code(), 1);
    assert_eq!(
        LinterError::MissingPrerequisite(String::new()).exit_code(),
        1
    );
}

#[test]
fn exit_code_representative_variants() {
    assert_eq!(LinterError::Usage("bad --flag".to_string()).exit_code(), 2);
    assert_eq!(LinterError::Other("boom".to_string()).exit_code(), 1);
    assert_eq!(
        LinterError::MissingPrerequisite("cargo-dylint not installed".to_string()).exit_code(),
        1
    );
    let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "missing");
    assert_eq!(LinterError::Io(io_err).exit_code(), 1);
    let json_err = serde_json::from_str::<i32>("not json").unwrap_err();
    assert_eq!(LinterError::Json(json_err).exit_code(), 1);
}
