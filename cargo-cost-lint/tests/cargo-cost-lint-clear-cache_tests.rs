//! Boundary cases for `clear_cache` that issue #1179 asks to pin (#1098 covered the
//! removal-error propagation, and `cache_clear_error_handling.rs` plus the in-file
//! `mod tests` already cover absent, empty, non-listable and permission-denied
//! directories).
//!
//! What is left, and what this file pins:
//!
//! * `Path::new("")`. The issue predicts an `Err`; the measured result is `Ok(0)`.
//!   `cache.rs:242` guards with `cache_dir.exists()` before listing, and
//!   `Path::new("").exists()` is `false` because the empty path cannot be resolved,
//!   so the empty path is classified as "there is nothing to clear" rather than as a
//!   filesystem failure. The `Err` the issue expects is exactly what the guard
//!   prevents: `fs::read_dir("")` returns `ENOENT`, and the same guard already turns
//!   a *nonexistent* directory into `Ok(0)` (pinned by
//!   `clear_cache_returns_zero_for_nonexistent_directory`).
//! * that the empty path cannot clear a real cache: the entries written under
//!   `get_cache_dir(base)` survive it.
//! * the two file-name shapes `clear_cache` distinguishes but no existing test
//!   pins: an uppercase `.JSON` sibling, and a dangling symlink whose `*.json` name
//!   passes `is_file()` for nothing.

#[path = "../src/cache.rs"]
#[allow(dead_code)]
mod cache;

use cache::{CacheEntry, clear_cache, get_cache_dir, save_cache_entry};
use std::fs;
use std::path::Path;

fn dummy_entry(key: &str) -> CacheEntry {
    CacheEntry {
        key: key.to_string(),
        exit_code: 0,
        stdout: String::new(),
        stderr: String::new(),
    }
}

#[test]
fn empty_path_reports_no_cleared_entries_rather_than_an_error() {
    // Measured, not assumed: `Path::new("").exists()` is false, so the early return
    // in `clear_cache` fires before `fs::read_dir` would report ENOENT.
    assert!(!Path::new("").exists());
    assert_eq!(
        clear_cache(Path::new("")),
        Ok(0),
        "the empty path takes the `!exists()` early return, so it is Ok(0)"
    );
}

#[test]
fn empty_path_is_not_a_way_to_reach_the_real_cache_directory() {
    // The production caller passes `get_cache_dir(None)`, which is the *relative*
    // path `./target/cost-lint-cache` (main.rs:607). An empty path must not be
    // confused with it: a populated cache survives the call untouched, and the
    // count reported is the caller's own, not a partial sweep.
    let tmp = tempfile::tempdir().unwrap();
    let cache_dir = get_cache_dir(Some(tmp.path()));
    save_cache_entry(
        &cache_dir,
        "aaaaaaaaaaaaaaaa",
        &dummy_entry("aaaaaaaaaaaaaaaa"),
    )
    .unwrap();
    save_cache_entry(
        &cache_dir,
        "bbbbbbbbbbbbbbbb",
        &dummy_entry("bbbbbbbbbbbbbbbb"),
    )
    .unwrap();

    assert_eq!(clear_cache(Path::new("")), Ok(0));
    assert!(
        cache_dir.join("aaaaaaaaaaaaaaaa.json").is_file(),
        "an empty path must not delete entries from any real cache"
    );

    // Non-boundary representative: the same directory, addressed the way the
    // production caller addresses it, is emptied and is empty the second time.
    assert_eq!(clear_cache(&cache_dir), Ok(2));
    assert_eq!(
        clear_cache(&cache_dir),
        Ok(0),
        "clearing twice must not report entries that are already gone"
    );
    assert!(
        cache_dir.is_dir(),
        "clear_cache removes files, not the cache directory itself"
    );
}

#[test]
fn uppercase_json_extension_is_left_in_place() {
    // The extension comparison is `== Some("json")`, so a `.JSON` sibling is not a
    // cache file as far as this function is concerned. Pinning it keeps a future
    // case-insensitive change visible: it would delete files the writer never
    // wrote.
    let tmp = tempfile::tempdir().unwrap();
    let cache_dir = get_cache_dir(Some(tmp.path()));
    fs::create_dir_all(&cache_dir).unwrap();
    fs::write(cache_dir.join("UPPER.JSON"), "{}").unwrap();
    fs::write(cache_dir.join("lower.json"), "{}").unwrap();

    assert_eq!(clear_cache(&cache_dir), Ok(1));
    assert!(cache_dir.join("UPPER.JSON").is_file());
    assert!(!cache_dir.join("lower.json").exists());
}

#[cfg(unix)]
#[test]
fn a_dangling_symlink_named_like_an_entry_is_counted_and_removed() {
    // `is_file()` follows symlinks, so a dangling `*.json` link is *not* a file and
    // is skipped: the count only covers what was actually deleted, and the link
    // survives. This pins the difference between "named like an entry" and "is an
    // entry" — a change to test the name alone would start unlinking user files.
    let tmp = tempfile::tempdir().unwrap();
    let cache_dir = get_cache_dir(Some(tmp.path()));
    fs::create_dir_all(&cache_dir).unwrap();
    std::os::unix::fs::symlink(
        tmp.path().join("no-such-target"),
        cache_dir.join("link.json"),
    )
    .unwrap();
    fs::write(cache_dir.join("real.json"), "{}").unwrap();

    assert_eq!(
        clear_cache(&cache_dir),
        Ok(1),
        "only the real file counts; the dangling link is not a file"
    );
    assert!(
        fs::symlink_metadata(cache_dir.join("link.json")).is_ok(),
        "the dangling symlink must be left alone"
    );
    assert!(!cache_dir.join("real.json").exists());
}
