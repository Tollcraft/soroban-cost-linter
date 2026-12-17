//! Boundary cases for `compute_source_hash` (#1176).
//!
//! The issue cites the signature as `compute_source_hash(dir: &Path)`; the function on
//! `main` is `compute_source_hash(dir: &Path, custom_config: Option<&Path>)` at
//! `cache.rs:133` — the second parameter arrived with #1097 and the in-file tests and
//! `cache_config_invalidation.rs` both pass it, so every call here does too.
//!
//! The empty path is a genuine boundary for this function: `cache.rs:146` turns the
//! first walker error into `Err`, and the one production caller (main.rs:730) replaces
//! any `Err` with the literal `"unknown-source"`, so this is the input where the hash
//! stops being a content hash at all.

#[path = "../src/cache.rs"]
#[allow(dead_code)]
mod cache;

use cache::compute_source_hash;
use std::fs;
use std::path::Path;

#[test]
fn empty_path_is_a_walk_failure_not_a_hash() {
    // Measured: the `ignore` walker cannot open the empty path, so the `?` at
    // cache.rs:146 fires and the function returns the documented `Err` arm. It does
    // not panic, and it does not fall through to the empty-set hash an empty
    // *directory* produces (cache.rs tests pin that at `Ok`).
    let err = compute_source_hash(Path::new(""), None).expect_err("the empty path must not hash");
    assert!(
        err.starts_with("Error scanning workspace files: "),
        "unexpected error text: {err}"
    );
    // Measured text on the pinned toolchain is
    // `Error scanning workspace files: : IO error for operation on : No such file or
    // directory (os error 2)` — the scan root appears twice in the message and both
    // times as nothing, so a user reading it gets no clue about which path failed.
    assert!(
        err.contains("IO error for operation on : "),
        "the empty path leaves a blank scan root in the message: {err}"
    );
    assert!(
        err.ends_with("No such file or directory (os error 2)"),
        "the underlying cause is ENOENT: {err}"
    );

    // Same answer twice: the failure is a property of the input, not of ordering.
    let again = compute_source_hash(Path::new(""), None)
        .expect_err("the empty path must not hash on a second call either");
    assert_eq!(err, again);
}

#[test]
fn a_custom_config_cannot_rescue_the_empty_path() {
    // The config contribution is appended after the walk, so an unreadable scan root
    // still short-circuits before `custom_config` is looked at.
    let tmp = tempfile::tempdir().unwrap();
    let config = tmp.path().join("budget.toml");
    fs::write(&config, "[lints]\n").unwrap();

    assert!(compute_source_hash(Path::new(""), Some(&config)).is_err());
}

#[test]
fn an_unresolvable_path_and_the_empty_path_fail_for_the_same_reason() {
    // The empty path is not special-cased; it fails where any missing path fails. The
    // only difference is the scan root the message names, which for the empty path is
    // the empty string.
    let tmp = tempfile::tempdir().unwrap();
    let missing = tmp.path().join("absent/deeper");
    let deep = compute_source_hash(&missing, None).expect_err("a missing scan root is an error");
    let empty = compute_source_hash(Path::new(""), None).expect_err("the empty path is an error");

    const SAME_REASON: &str = ": IO error for operation on ";
    assert!(deep.contains(SAME_REASON) && empty.contains(SAME_REASON));
    assert!(
        deep.ends_with("No such file or directory (os error 2)")
            && empty.ends_with("No such file or directory (os error 2)"),
        "both arms reach ENOENT: {deep} / {empty}"
    );
    assert!(deep.contains(&missing.display().to_string()));
    assert!(
        !empty.contains(&tmp.path().display().to_string()),
        "the empty path names no directory in its own error: {empty}"
    );
}

#[test]
fn a_relative_path_that_exists_is_not_the_empty_path() {
    // The caller in main.rs:730 passes `Path::new(".")`, so "relative" alone must not
    // be what makes the boundary fail. This is the contrast case: the empty path
    // fails because nothing resolves, not because it lacks a leading separator.
    assert!(Path::new(".").exists());
    assert!(
        compute_source_hash(Path::new("."), None).is_ok(),
        "the production input shape (a relative directory that exists) must still hash"
    );
}

#[test]
fn a_file_where_a_directory_is_expected_hashes_the_empty_set() {
    // Measured: this returns `cbf29ce484222325`, the FNV-1a offset basis with nothing
    // folded in. `ignore::WalkBuilder` does yield the file itself, and it survives the
    // `.rs` filter, but `path.strip_prefix(dir)` gives the empty path and
    // `dir.join("")` re-reads as `<file>/`, which is not readable, so the content is
    // skipped. The result is therefore indistinguishable from an empty directory —
    // pinning the equality, because "it looked like it hashed the file" is the failure
    // mode here.
    let tmp = tempfile::tempdir().unwrap();
    let empty_dir = tmp.path().join("nothing-here");
    fs::create_dir_all(&empty_dir).unwrap();
    let file = tmp.path().join("lib.rs");
    fs::write(&file, "fn expensive() {}").unwrap();

    let empty_hash = compute_source_hash(&empty_dir, None).unwrap();
    let file_hash = compute_source_hash(&file, None)
        .expect("a file scan root must not error, it just finds nothing to read");

    assert_eq!(
        file_hash, empty_hash,
        "a file passed as the scan root must hash the empty set"
    );
}

#[cfg(unix)]
#[test]
fn one_unreadable_subdirectory_fails_the_whole_hash() {
    // The same `Err` arm, reached from an input that exists: the walker reports the
    // directory it cannot read, and `cache.rs:146` propagates instead of skipping it.
    // This matters because of what the caller does with the error — see
    // `main.rs:730`, which substitutes the literal `"unknown-source"` — so a single
    // locked directory in a workspace stops the source hash from identifying the
    // workspace at all.
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/lib.rs"), "fn f() {}").unwrap();

    use std::os::unix::fs::PermissionsExt;
    // SAFETY: getuid is a standard POSIX C function with no preconditions.
    unsafe extern "C" {
        fn getuid() -> u32;
    }
    if unsafe { getuid() } == 0 {
        // root reads any mode bits, so the case cannot be driven here.
        return;
    }
    let locked = dir.join("locked");
    fs::create_dir_all(&locked).unwrap();
    fs::write(locked.join("inner.rs"), "fn g() {}").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

    let err = compute_source_hash(dir, None)
        .expect_err("an unreadable directory must surface rather than be skipped");
    assert!(err.contains("Error scanning workspace files: "), "{err}");
    assert!(err.contains("Permission denied"), "{err}");

    // Restore so the tempdir can be removed, and show the hash is recoverable.
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(compute_source_hash(dir, None).is_ok());
}

#[test]
fn a_representative_workspace_hashes_to_stable_lowercase_hex() {
    // The non-boundary case the issue asks for, expressed as the properties the cache
    // key actually depends on: a fixed length, a lowercase-hex alphabet, and
    // repeatability across calls.
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/lib.rs"), "pub fn f() {}").unwrap();
    fs::write(dir.join("Cargo.toml"), "[package]\nname = \"fixture\"\n").unwrap();

    let first = compute_source_hash(dir, None).unwrap();
    let second = compute_source_hash(dir, None).unwrap();

    assert_eq!(first, second, "the same tree must hash the same twice");
    assert_eq!(
        first.len(),
        16,
        "FNV-1a is written as 16 hex chars: {first}"
    );
    assert!(
        first
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
        "the hash must be lowercase hex: {first}"
    );
}
