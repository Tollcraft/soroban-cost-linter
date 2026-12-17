//! Boundary cases for `get_toolchain_version` (#1177).
//!
//! The issue describes the boundary input as "(no arguments)" and the expected result
//! as an empty string. Neither arm of `cache.rs:202` can produce one: on success it
//! returns the trimmed `rustc -Vv` banner, and on any failure — `rustc` missing, or a
//! non-zero exit — it returns the literal `"unknown-toolchain"`. What is measurable is
//! the property both arms share, and that is what this suite pins: a non-empty,
//! trimmed, process-stable string. The empty-string case is asserted *through its
//! consequence* instead, because if a future change did return `""` the cache key would
//! change for every run, which is the regression worth catching.

#[path = "../src/cache.rs"]
#[allow(dead_code)]
mod cache;

use cache::{ABSENT_LINTIGNORE_HASH, CacheKey, get_toolchain_version};

fn key_with(toolchain: &str) -> CacheKey {
    CacheKey {
        linter_version: "0.1.1".to_string(),
        toolchain: toolchain.to_string(),
        lint_flags: vec![],
        package_args: vec![],
        output_format: "text".to_string(),
        source_hash: "source".to_string(),
        diff_scope: "all".to_string(),
        lintignore_hash: ABSENT_LINTIGNORE_HASH.to_string(),
    }
}

#[test]
fn the_value_is_never_empty_however_rustc_resolves() {
    // Measured against the real toolchain, and against the fallback the function
    // writes when `rustc` is unavailable or exits non-zero. Both are non-empty, which
    // is the property `main.rs:732` relies on when it puts the value in a cache key.
    let value = get_toolchain_version();
    assert!(
        !value.is_empty(),
        "an empty toolchain string is not reachable here"
    );
    assert!(
        value.starts_with("rustc ") || value == "unknown-toolchain",
        "expected the rustc banner or the documented fallback, got {value:?}"
    );
}

#[test]
fn the_value_is_trimmed_at_both_ends() {
    // `cache.rs:205` calls `.trim()` on `String::from_utf8_lossy(&out.stdout)`, which
    // is what keeps the trailing newline of `rustc -Vv` out of the cache key.
    let value = get_toolchain_version();
    assert_eq!(
        value,
        value.trim(),
        "leading/trailing whitespace must be stripped"
    );
    assert!(
        !value.ends_with('\n') && !value.ends_with('\r'),
        "the banner's trailing newline must not survive: {value:?}"
    );
}

#[test]
fn repeated_calls_in_one_process_agree() {
    // The function re-shells `rustc` on every call, so a value that moved between
    // calls would make the key un-reproducible within a single run and every cache
    // write a miss for the next.
    assert_eq!(get_toolchain_version(), get_toolchain_version());
}

#[test]
fn the_success_arm_is_the_whole_banner_including_the_host_triple() {
    // The non-boundary case: what the function actually returns on a normal machine.
    // `-Vv` is multi-line, and `.trim()` only removes the outer whitespace, so the
    // cache key embeds the host triple and the release line, not just the version
    // line. Measured here: 207 bytes over seven lines — `rustc 1.97.0-nightly (…)`,
    // `binary:`, `commit-hash:`, `commit-date:`, `host:`, `release:`, `LLVM version:`.
    // That is deliberate and load-bearing — the host line is what stops a cache entry
    // written on one machine being replayed on another — so it is pinned here rather
    // than left to the implementation comment.
    let value = get_toolchain_version();
    if value == "unknown-toolchain" {
        // The fallback arm cannot be driven from a test without editing production
        // code or mutating the process PATH (unsafe in edition 2024, and racy against
        // the sibling tests in this binary). Skip rather than fake it.
        return;
    }
    assert!(
        value.contains('\n'),
        "expected the multi-line -Vv banner: {value:?}"
    );
    let first = value.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("rustc "),
        "first line is the banner: {first:?}"
    );
    assert!(
        value.contains("host:"),
        "the banner must carry the host line, which is part of the cache key: {value:?}"
    );
}

#[test]
fn an_empty_toolchain_would_invalidate_every_entry() {
    // The cost of the behaviour the issue predicts. `CacheKey::compute_hash` mixes the
    // toolchain through the format string, so "" is not a neutral value: it is a
    // different key, and every entry written before the change is silently dead.
    let real = get_toolchain_version();
    let real_key = key_with(&real).compute_hash();
    let empty_key = key_with("").compute_hash();

    assert_eq!(real_key.len(), 16);
    assert_eq!(empty_key.len(), 16);
    assert_ne!(
        real_key, empty_key,
        "the toolchain is part of the key, so an empty value is a full cache flush"
    );
}
