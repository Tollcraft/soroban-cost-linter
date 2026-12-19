//! Boundary pin for `compute_file_hash` (`cargo-cost-lint/src/cache.rs`), issue #1221.
//!
//! #1221 names `temporary` in `soroban_cost_lints/ui/extend_ttl_in_loop.rs`, a mock-SDK
//! method inside a dylint UI-test fixture that is never linked and so cannot be called from
//! a test. As with the fixture-targeted issues resolved by #1293 and #1298, this pins a
//! real, currently-untested `cargo-cost-lint` function instead.
//!
//! The boundary input is a path that does not exist: `compute_file_hash` returns the sentinel
//! `ABSENT_LINTIGNORE_HASH` (`"absent"`) rather than hashing. For a file that does exist it
//! returns a deterministic 16-hex-digit FNV-1a digest over the path plus the file contents.

#[path = "../src/cache.rs"]
#[allow(dead_code)]
mod cache;

use cache::{ABSENT_LINTIGNORE_HASH, compute_file_hash};
use std::path::Path;

#[test]
fn compute_file_hash_boundary_missing_path_is_absent() {
    let missing = Path::new("this/path/definitely/does/not/exist/soroban-cost.lock");
    assert_eq!(compute_file_hash(missing), ABSENT_LINTIGNORE_HASH);
    assert_eq!(compute_file_hash(missing), "absent");
}

#[test]
fn compute_file_hash_existing_file_is_deterministic_and_content_sensitive() {
    let dir = tempfile::tempdir().expect("create temp dir");
    let path = dir.path().join("f.txt");
    std::fs::write(&path, b"hello").expect("write fixture file");

    let first = compute_file_hash(&path);
    let second = compute_file_hash(&path);
    assert_eq!(first, second, "same path and contents hash identically");
    assert_eq!(first.len(), 16, "16 lowercase hex digits");
    assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(first, ABSENT_LINTIGNORE_HASH);

    std::fs::write(&path, b"hello world").expect("rewrite fixture file");
    assert_ne!(
        compute_file_hash(&path),
        first,
        "a content change changes the hash"
    );
}
