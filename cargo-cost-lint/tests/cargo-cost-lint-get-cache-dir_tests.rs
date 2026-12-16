//! Boundary behaviour of `get_cache_dir` (`cargo-cost-lint/src/cache.rs:82`),
//! issue #1175.
//!
//! Issue premise correction: the ticket expects `Path::new("")` to yield "the
//! type's zero or empty value". It does not: the function is
//! `base.join("target").join("cost-lint-cache")`, so an empty base produces
//! the relative path `target/cost-lint-cache`. Joining onto an empty path
//! simply yields the joined component, which is the behaviour pinned here.

#[path = "../src/cache.rs"]
#[allow(dead_code)]
mod cache;

use cache::get_cache_dir;
use std::path::{Component, Path, PathBuf};

#[test]
fn the_boundary_input_is_a_relative_path_not_an_empty_one() {
    let dir = get_cache_dir(Some(Path::new("")));

    assert_eq!(dir, PathBuf::from("target/cost-lint-cache"));
    assert!(!dir.as_os_str().is_empty());
    assert!(!dir.is_absolute());
    assert_eq!(dir.components().count(), 2);
}

#[test]
fn no_argument_falls_back_to_the_current_directory() {
    let implicit = get_cache_dir(None);
    let explicit_dot = get_cache_dir(Some(Path::new(".")));

    assert_eq!(implicit, PathBuf::from("./target/cost-lint-cache"));
    assert_eq!(implicit, explicit_dot);
    assert_eq!(implicit.components().count(), 3);
    // `.` and the empty base name the same location on disk while remaining
    // distinct `PathBuf` values, which is why callers must not string-compare
    // cache directories.
    assert_ne!(implicit, get_cache_dir(Some(Path::new(""))));
    assert_eq!(
        implicit.components().next(),
        Some(Component::CurDir),
        "the default base is the current directory"
    );
}

#[test]
fn the_non_boundary_input_extends_an_absolute_base() {
    let base = Path::new("/tmp/cost-lint-workspace");
    let dir = get_cache_dir(Some(base));

    assert_eq!(
        dir,
        PathBuf::from("/tmp/cost-lint-workspace/target/cost-lint-cache")
    );
    assert!(dir.is_absolute());
    assert!(dir.starts_with(base));
    assert_eq!(dir.components().count(), base.components().count() + 2);
}

#[test]
fn the_last_two_components_are_always_target_and_cost_lint_cache() {
    let bases = [
        "", ".", "..", "/", "/x", "/tmp/", "a//b", "a/./b", "~/cache", "target",
    ];
    for base in bases {
        let dir = get_cache_dir(Some(Path::new(base)));
        let name = |p: Option<&Path>| {
            p.and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().into_owned())
        };

        assert_eq!(
            name(Some(dir.as_path())).as_deref(),
            Some("cost-lint-cache"),
            "base {base:?} changed the cache directory name"
        );
        assert_eq!(
            name(dir.parent()).as_deref(),
            Some("target"),
            "base {base:?} changed the cache parent directory"
        );
    }
}

#[test]
fn the_input_is_used_verbatim_without_normalisation_or_tilde_expansion() {
    // No canonicalization happens, so a trailing slash, a doubled separator and
    // a leading `~` all survive into the result. This matters because the same
    // string is later used to create and clear the directory.
    assert_eq!(
        get_cache_dir(Some(Path::new("/tmp/"))),
        PathBuf::from("/tmp/target/cost-lint-cache")
    );
    assert_eq!(
        get_cache_dir(Some(Path::new("a//b"))),
        PathBuf::from("a//b/target/cost-lint-cache")
    );
    assert_eq!(
        get_cache_dir(Some(Path::new(".."))),
        PathBuf::from("../target/cost-lint-cache")
    );
    assert_eq!(
        get_cache_dir(Some(Path::new("~/cache"))),
        PathBuf::from("~/cache/target/cost-lint-cache")
    );
}

#[test]
fn resolving_the_path_touches_no_filesystem() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = get_cache_dir(Some(tmp.path()));

    assert!(!dir.exists(), "get_cache_dir must not create anything");
    assert_eq!(dir.parent(), Some(tmp.path().join("target").as_path()));

    // A second call with the same base is equal and still creates nothing.
    assert_eq!(get_cache_dir(Some(tmp.path())), dir);
    assert!(!tmp.path().join("target").exists());
}
