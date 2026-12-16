//! Boundary behaviour of `CacheKey::compute_hash`
//! (`cargo-cost-lint/src/cache.rs:48`), issue #1174.
//!
//! Issue premise correction: the ticket expects the boundary case to produce
//! "an empty string". It does not: an all-empty key still hashes the field
//! framing, so it returns 16 hex characters. What matters for a cache key is
//! that it is stable, that every field participates, and that one field's
//! content cannot impersonate the next field's name - the pins below.
//!
//! The goldens are absolute values measured against the algorithm in the
//! source, so they fail if the hashed stream changes in either direction
//! (constants renamed, a field dropped, separators reordered).

#[path = "../src/cache.rs"]
#[allow(dead_code)]
mod cache;

use cache::{ABSENT_LINTIGNORE_HASH, CACHE_KEY_FORMAT, CacheKey, DeterministicHasher};

/// A key with the values `tests/cache_key_inputs.rs` uses as its baseline.
fn key() -> CacheKey {
    CacheKey {
        linter_version: "0.1.1".to_string(),
        toolchain: "test-toolchain".to_string(),
        lint_flags: vec![],
        package_args: vec![],
        output_format: "text".to_string(),
        source_hash: "source-v1".to_string(),
        diff_scope: "all".to_string(),
        lintignore_hash: ABSENT_LINTIGNORE_HASH.to_string(),
    }
}

#[test]
fn the_boundary_input_hashes_the_framing_rather_than_returning_empty() {
    let mut empty = key();
    empty.linter_version = String::new();
    empty.toolchain = String::new();
    empty.output_format = String::new();
    empty.source_hash = String::new();
    empty.diff_scope = String::new();
    empty.lintignore_hash = String::new();

    let hash = empty.compute_hash();
    assert_eq!(hash, "fbf98ecbb71e2b7b");
    assert_eq!(hash.len(), 16);
    assert!(!hash.is_empty());
    // An all-empty key is still distinct from the populated baseline key, so a
    // key built from unset fields can never hit a real entry's file name.
    assert_ne!(hash, key().compute_hash());
}

#[test]
fn the_non_boundary_input_is_stable_and_absolute() {
    assert_eq!(key().compute_hash(), "6d5401da49530a37");

    let mut one_flag = key();
    one_flag.lint_flags = vec!["-D soroban_storage_in_loop".to_string()];
    assert_eq!(one_flag.compute_hash(), "d279297ffdb9f5bd");

    // Repeated calls and clones agree; hashing has no internal state.
    assert_eq!(one_flag.compute_hash(), one_flag.clone().compute_hash());
    assert_eq!(
        one_flag.compute_hash(),
        CacheKey {
            lint_flags: vec!["-D soroban_storage_in_loop".to_string()],
            ..key()
        }
        .compute_hash()
    );
}

#[test]
fn compute_hash_equals_the_documented_stream_rebuilt_by_hand() {
    // This is the strongest pin available without touching production code:
    // the exact byte stream, including CACHE_KEY_FORMAT and every `;name:`
    // separator, is reproduced here. Any change to what is hashed - a renamed
    // constant, a dropped field, a moved separator - breaks this equality.
    let mut hasher = DeterministicHasher::new();
    hasher.write_str(CACHE_KEY_FORMAT);
    hasher.write_str(";linter_version:");
    hasher.write_str("0.1.1");
    hasher.write_str(";toolchain:");
    hasher.write_str("test-toolchain");
    hasher.write_str(";lint_flags:");
    hasher.write_str(";package_args:");
    hasher.write_str(";output_format:");
    hasher.write_str("text");
    hasher.write_str(";source_hash:");
    hasher.write_str("source-v1");
    hasher.write_str(";diff_scope:");
    hasher.write_str("all");
    hasher.write_str(";lintignore_hash:");
    hasher.write_str(ABSENT_LINTIGNORE_HASH);

    assert_eq!(hasher.finish_hex(), key().compute_hash());
    assert_eq!(hasher.finish_hex(), "6d5401da49530a37");
}

#[test]
fn the_format_constant_is_part_of_the_hashed_stream() {
    // `CACHE_KEY_FORMAT` exists so a v2 key can never match a v1 entry. If the
    // constant were excluded from the stream, changing it would not move the
    // hash, and this assertion (a hand-built stream without it) would match.
    let mut without_format = DeterministicHasher::new();
    without_format.write_str(";linter_version:");
    without_format.write_str("0.1.1");
    without_format.write_str(";toolchain:");
    without_format.write_str("test-toolchain");
    without_format.write_str(";lint_flags:");
    without_format.write_str(";package_args:");
    without_format.write_str(";output_format:");
    without_format.write_str("text");
    without_format.write_str(";source_hash:");
    without_format.write_str("source-v1");
    without_format.write_str(";diff_scope:");
    without_format.write_str("all");
    without_format.write_str(";lintignore_hash:");
    without_format.write_str(ABSENT_LINTIGNORE_HASH);

    assert_ne!(without_format.finish_hex(), key().compute_hash());
}

#[test]
fn a_field_value_cannot_impersonate_the_next_field_name() {
    // The framed case: an attacker-controlled field cannot smuggle the next
    // separator. These two keys read the same at a glance but must differ.
    let shifted = CacheKey {
        linter_version: String::new(),
        toolchain: "x".to_string(),
        ..key()
    };
    let injected = CacheKey {
        linter_version: ";toolchain:x".to_string(),
        toolchain: String::new(),
        ..key()
    };

    assert_eq!(shifted.compute_hash(), "756ec04598cad581");
    assert_eq!(injected.compute_hash(), "3c256071dbf04c91");
    assert_ne!(shifted.compute_hash(), injected.compute_hash());
}

#[test]
fn list_fields_are_terminated_by_a_comma_that_also_ends_the_section() {
    // Documents current behaviour rather than ideal behaviour: the list
    // sections write `value,` per element with no per-element framing, so one
    // element containing a comma hashes the same as two elements. Reported in
    // the PR body; not fixed here because the issue scope is tests only.
    let split = CacheKey {
        lint_flags: vec!["-A a".to_string(), "-W b".to_string()],
        ..key()
    };
    let joined = CacheKey {
        lint_flags: vec!["-A a,-W b".to_string()],
        ..key()
    };

    assert_eq!(split.compute_hash(), "210f2164cf2b9816");
    assert_eq!(split.compute_hash(), joined.compute_hash());

    let split_args = CacheKey {
        package_args: vec!["--package".to_string(), "x".to_string()],
        ..key()
    };
    let joined_args = CacheKey {
        package_args: vec!["--package,x".to_string()],
        ..key()
    };
    assert_eq!(split_args.compute_hash(), joined_args.compute_hash());
}

#[test]
fn every_field_moves_the_hash_on_its_own() {
    let base = key().compute_hash();
    let mut changed = key();
    changed.linter_version = "0.1.2".to_string();
    assert_ne!(changed.compute_hash(), base);

    let mut changed = key();
    changed.toolchain = "rustc 1.86.0".to_string();
    assert_ne!(changed.compute_hash(), base);

    let mut changed = key();
    changed.lint_flags = vec!["-A foo".to_string()];
    assert_ne!(changed.compute_hash(), base);

    let mut changed = key();
    changed.package_args = vec!["--workspace".to_string()];
    assert_ne!(changed.compute_hash(), base);

    let mut changed = key();
    changed.output_format = "json".to_string();
    assert_ne!(changed.compute_hash(), base);

    let mut changed = key();
    changed.source_hash = "source-v2".to_string();
    assert_ne!(changed.compute_hash(), base);

    let mut changed = key();
    changed.diff_scope = "diff-only".to_string();
    assert_ne!(changed.compute_hash(), base);

    let mut changed = key();
    changed.lintignore_hash = "0123456789ab".to_string();
    assert_ne!(changed.compute_hash(), base);
}
