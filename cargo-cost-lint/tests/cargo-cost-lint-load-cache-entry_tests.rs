//! Boundary cases for `load_cache_entry` (#1178). The in-file `mod tests` covers a
//! nonexistent key, corrupt JSON and a normal round-trip with a hand-written key, so
//! this file pins the inputs a caller can supply but no test reached: an empty
//! directory, an empty key, and a key that is not a single path component.
//!
//! `load_cache_entry` has three failure exits, all of which are a plain cache miss:
//! the candidate is not a file (`cache.rs:213`), the read fails (`:216`), or the
//! bytes do not deserialize into a `CacheEntry` (`:217`). The boundary assertions
//! below therefore pin *which* exit each input takes, because a future change that
//! turned a miss into a panic, or a miss into "load whatever shares this name",
//! would otherwise stay invisible until a stale entry was replayed as a result.

#[path = "../src/cache.rs"]
#[allow(dead_code)]
mod cache;

use cache::{ABSENT_LINTIGNORE_HASH, CacheEntry, CacheKey, load_cache_entry, save_cache_entry};
use std::fs;
use std::path::Path;

fn key_hash() -> String {
    CacheKey {
        linter_version: "0.1.1".to_string(),
        toolchain: "rustc test-toolchain".to_string(),
        lint_flags: vec![],
        package_args: vec![],
        output_format: "text".to_string(),
        source_hash: "source".to_string(),
        diff_scope: "all".to_string(),
        lintignore_hash: ABSENT_LINTIGNORE_HASH.to_string(),
    }
    .compute_hash()
}

#[test]
fn empty_cache_dir_and_empty_key_miss_through_a_relative_candidate() {
    // `Path::new("").join(".json")` is the *relative* path `.json` (measured on the
    // pinned toolchain), so this boundary case is decided by the process working
    // directory rather than by the function. The assertion is only worth anything
    // with its precondition stated: there is no `.json` file to find. If one is ever
    // added to the crate root, this fails loudly instead of passing for a new and
    // different reason.
    assert_eq!(Path::new("").join(".json"), Path::new(".json"));
    assert!(
        !Path::new(".json").is_file(),
        "precondition: the crate root holds no `.json` file for the relative candidate to find"
    );
    assert!(load_cache_entry(Path::new(""), "").is_none());
}

#[test]
fn an_empty_key_is_not_a_sentinel_it_is_a_dotfile_name() {
    // The other half of the same boundary: inside a directory that really does hold
    // `.json`, the empty key resolves to that dotfile and loads. So `("")` is not
    // "invalid, therefore miss" — it is a name like any other, and the miss above is
    // purely a missing file.
    let tmp = tempfile::tempdir().unwrap();
    let cache_dir = tmp.path().join("cache");
    fs::create_dir_all(&cache_dir).unwrap();

    assert!(
        load_cache_entry(&cache_dir, "").is_none(),
        "no `.json` yet, so the empty key is a miss"
    );

    let entry = CacheEntry {
        key: String::new(),
        exit_code: 7,
        stdout: "out".to_string(),
        stderr: "err".to_string(),
    };
    fs::write(
        cache_dir.join(".json"),
        serde_json::to_string(&entry).unwrap(),
    )
    .unwrap();
    assert_eq!(load_cache_entry(&cache_dir, ""), Some(entry));
}

#[test]
fn a_directory_named_like_an_entry_is_a_miss() {
    // `cache.rs:213` checks `is_file()`, not `exists()`: a directory called
    // `<key>.json` is skipped instead of being read (which would be EINVAL/EISDIR).
    let tmp = tempfile::tempdir().unwrap();
    let cache_dir = tmp.path().join("cache");
    fs::create_dir_all(cache_dir.join("shadowed.json")).unwrap();

    assert!(load_cache_entry(&cache_dir, "shadowed").is_none());
}

#[test]
fn a_file_that_cannot_be_read_is_a_miss_not_an_error() {
    // The `fs::read_to_string(...).ok()?` exit: an entry that exists but cannot be
    // read degrades to a miss, so the run recomputes instead of failing.
    let tmp = tempfile::tempdir().unwrap();
    let cache_dir = tmp.path().join("cache");
    fs::create_dir_all(&cache_dir).unwrap();
    let path = cache_dir.join("unreadable.json");
    fs::write(&path, "{\"key\":\"unreadable\"}").unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // SAFETY: getuid is a standard POSIX C function with no preconditions.
        unsafe extern "C" {
            fn getuid() -> u32;
        }
        if unsafe { getuid() } == 0 {
            // root bypasses the mode bits, so the case cannot be driven here.
            return;
        }
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        assert!(
            load_cache_entry(&cache_dir, "unreadable").is_none(),
            "an unreadable entry must be treated as a cache miss"
        );
        // Restore so the tempdir can be removed.
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    }

    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

#[test]
fn well_formed_json_of_the_wrong_shape_is_a_miss() {
    // `serde_json::from_str(...).ok()?` is the third exit, and the only one a
    // hand-corrupted or older-format entry can reach. `cache.rs`'s own test feeds
    // `not valid json {{{`, which fails at the parser instead.
    let tmp = tempfile::tempdir().unwrap();
    let cache_dir = tmp.path().join("cache");
    fs::create_dir_all(&cache_dir).unwrap();
    fs::write(
        cache_dir.join("partial.json"),
        r#"{"key":"partial","exit_code":0}"#,
    )
    .unwrap();
    fs::write(cache_dir.join("array.json"), "[1,2,3]").unwrap();

    assert!(load_cache_entry(&cache_dir, "partial").is_none());
    assert!(load_cache_entry(&cache_dir, "array").is_none());
}

#[test]
fn the_key_is_joined_without_confinement_to_the_cache_directory() {
    // `cache_dir.join(format!("{key}.json"))` does not reject a key containing a
    // path separator, so a key like `../sibling` reads outside the cache directory.
    // This is a behaviour pin, not a report: every production key is the 16-character
    // lowercase hex from `CacheKey::compute_hash` (`cache.rs:77`), which cannot
    // contain a separator, so no caller reaches this. It is written down because
    // that property is what keeps it harmless, and it would stop being harmless the
    // moment a key came from a flag or a file name.
    let tmp = tempfile::tempdir().unwrap();
    let cache_dir = tmp.path().join("cache");
    fs::create_dir_all(&cache_dir).unwrap();
    let entry = CacheEntry {
        key: "outside".to_string(),
        exit_code: 0,
        stdout: String::new(),
        stderr: String::new(),
    };
    fs::write(
        tmp.path().join("outside.json"),
        serde_json::to_string(&entry).unwrap(),
    )
    .unwrap();

    assert_eq!(load_cache_entry(&cache_dir, "../outside"), Some(entry));
}

#[test]
fn a_representative_run_key_round_trips_and_a_neighbour_misses() {
    // Non-boundary case, driven the way main.rs:727-756 drives it: the key is a
    // computed cache-key hash, not a literal.
    let tmp = tempfile::tempdir().unwrap();
    let cache_dir = tmp.path().join("cache");
    let hash = key_hash();
    let entry = CacheEntry {
        key: hash.clone(),
        exit_code: 0,
        stdout: "3 warnings\n".to_string(),
        stderr: String::new(),
    };

    save_cache_entry(&cache_dir, &hash, &entry).unwrap();
    assert_eq!(load_cache_entry(&cache_dir, &hash), Some(entry));

    // A key that differs by one hex digit is a different file, not a fuzzy match.
    let mut neighbour = hash.clone();
    neighbour.replace_range(
        hash.len() - 1..,
        if hash.ends_with('0') { "1" } else { "0" },
    );
    assert!(load_cache_entry(&cache_dir, &neighbour).is_none());
}
