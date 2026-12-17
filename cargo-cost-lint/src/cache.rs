use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// 64-bit FNV-1a deterministic hasher for cross-process cache keys.
#[derive(Default)]
pub struct DeterministicHasher {
    state: u64,
}

impl DeterministicHasher {
    pub fn new() -> Self {
        Self {
            state: 0xcbf29ce484222325, // FNV offset basis
        }
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= byte as u64;
            self.state = self.state.wrapping_mul(0x100000001b3); // FNV prime
        }
    }

    pub fn write_str(&mut self, s: &str) {
        self.write_bytes(s.as_bytes());
    }

    pub fn finish_hex(&self) -> String {
        format!("{:016x}", self.state)
    }
}

/// Key containing all inputs that can affect the lint result for a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheKey {
    pub linter_version: String,
    pub toolchain: String,
    pub lint_flags: Vec<String>,
    pub package_args: Vec<String>,
    pub output_format: String,
    pub source_hash: String,
    /// Scope of the run: "all" for a full run, "diff-only" for a
    /// `--diff-only` filtered one. A cached full run must never be replayed
    /// for a filtered run or the other way round (#793).
    pub diff_scope: String,
    /// Content hash of the resolved `.lintignore`, or `absent` when none was
    /// found. The file's absence is a distinct input, so adding one later
    /// invalidates entries written before it existed (#793).
    pub lintignore_hash: String,
}

/// `lintignore_hash` for the no-`.lintignore` case.
pub const ABSENT_LINTIGNORE_HASH: &str = "absent";

/// Bumped when the inputs hashed into [`CacheKey::compute_hash`] change, so
/// entries written before the change can never match a new key's filename.
pub const CACHE_KEY_FORMAT: &str = "cache_key_format:v2";

/// Content hash of one file, or `absent` when the file does not exist.
#[allow(dead_code)]
pub fn compute_file_hash(path: &Path) -> String {
    match fs::read(path) {
        Ok(content) => {
            let mut hasher = DeterministicHasher::new();
            hasher.write_str(path.to_string_lossy().as_ref());
            hasher.write_bytes(&content);
            hasher.finish_hex()
        }
        Err(_) => ABSENT_LINTIGNORE_HASH.to_string(),
    }
}

impl CacheKey {
    /// Computes a deterministic hexadecimal hash for this cache key.
    pub fn compute_hash(&self) -> String {
        let mut hasher = DeterministicHasher::new();
        // The format string is part of the hashed input: renaming or adding
        // hashed fields (v2 added diff_scope and lintignore_hash, #793)
        // invalidates every entry written under the previous format.
        hasher.write_str(CACHE_KEY_FORMAT);
        hasher.write_str(";linter_version:");
        hasher.write_str(&self.linter_version);
        hasher.write_str(";toolchain:");
        hasher.write_str(&self.toolchain);
        hasher.write_str(";lint_flags:");
        for flag in &self.lint_flags {
            hasher.write_str(flag);
            hasher.write_str(",");
        }
        hasher.write_str(";package_args:");
        for arg in &self.package_args {
            hasher.write_str(arg);
            hasher.write_str(",");
        }
        hasher.write_str(";output_format:");
        hasher.write_str(&self.output_format);
        hasher.write_str(";source_hash:");
        hasher.write_str(&self.source_hash);
        hasher.write_str(";diff_scope:");
        hasher.write_str(&self.diff_scope);
        hasher.write_str(";lintignore_hash:");
        hasher.write_str(&self.lintignore_hash);
        hasher.finish_hex()
    }
}

/// Cached output and exit code for a linter run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheEntry {
    pub key: String,
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Returns the cache directory path, defaulting to `target/cost-lint-cache`.
pub fn get_cache_dir(base_dir: Option<&Path>) -> PathBuf {
    let base = base_dir.unwrap_or_else(|| Path::new("."));
    base.join("target").join("cost-lint-cache")
}

/// Computes a deterministic hash of all relevant source files in `dir`.
/// Respects `.gitignore` rules via the `ignore` crate.
///
/// `custom_config` is the path to a user-supplied `--config` file.  When
/// provided its contents join the hash so that editing the file invalidates
/// the cache.  `.cargo/config.toml` (relative to `dir`) is also always
/// included when it exists, because it controls linker flags, compiler
/// options, and Dylint paths that can alter lint results without touching
/// any Rust source file.
pub fn compute_source_hash(dir: &Path, custom_config: Option<&Path>) -> Result<String, String> {
    // Keep only paths during discovery. Retaining every file's contents until
    // after sorting needlessly duplicates the workspace in memory, especially
    // for large generated Rust sources.
    let mut files: Vec<PathBuf> = Vec::new();

    let walker = ignore::WalkBuilder::new(dir)
        .hidden(true)
        .parents(true)
        .git_ignore(true)
        .build();

    for result in walker {
        let entry = result.map_err(|e| format!("Error scanning workspace files: {}", e))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");

        let is_target = ext == "rs"
            || file_name == "Cargo.toml"
            || file_name == "Cargo.lock"
            || file_name == "budget.toml";

        if !is_target {
            continue;
        }

        if let Ok(rel_path) = path.strip_prefix(dir) {
            files.push(rel_path.to_path_buf());
        }
    }

    files.sort();

    let mut hasher = DeterministicHasher::new();
    for rel_path in files {
        let path = dir.join(&rel_path);
        let Ok(content) = fs::read(&path) else {
            continue;
        };
        hasher.write_str(&rel_path.to_string_lossy());
        hasher.write_bytes(&content);
    }

    // Include `.cargo/config.toml` when it exists: it controls linker flags,
    // compiler options, and Dylint paths that can change which lints fire.
    let cargo_config = dir.join(".cargo").join("config.toml");
    if let Ok(content) = fs::read(&cargo_config) {
        hasher.write_str(".cargo/config.toml");
        hasher.write_bytes(&content);
    }

    // Include the user-supplied `--config` file so that editing custom rules
    // invalidates the cache even when no Rust source changes.
    #[allow(clippy::collapsible_if)]
    if let Some(config_path) = custom_config {
        if let Ok(content) = fs::read(config_path) {
            hasher.write_str(&config_path.to_string_lossy());
            hasher.write_bytes(&content);
        }
    }

    Ok(hasher.finish_hex())
}

/// Returns the active rustc toolchain version information.
pub fn get_toolchain_version() -> String {
    let output = Command::new("rustc").arg("-Vv").output();
    match output {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        _ => "unknown-toolchain".to_string(),
    }
}

/// Loads a cached entry if it exists and is readable.
pub fn load_cache_entry(cache_dir: &Path, key_hash: &str) -> Option<CacheEntry> {
    let file_path = cache_dir.join(format!("{}.json", key_hash));
    if !file_path.is_file() {
        return None;
    }
    let data = fs::read_to_string(file_path).ok()?;
    serde_json::from_str(&data).ok()
}

/// Saves a cache entry to disk.
pub fn save_cache_entry(
    cache_dir: &Path,
    key_hash: &str,
    entry: &CacheEntry,
) -> Result<(), String> {
    fs::create_dir_all(cache_dir)
        .map_err(|e| format!("Failed to create cache directory: {}", e))?;
    let file_path = cache_dir.join(format!("{}.json", key_hash));
    let data = serde_json::to_string_pretty(entry)
        .map_err(|e| format!("Failed to serialize cache entry: {}", e))?;
    fs::write(file_path, data).map_err(|e| format!("Failed to write cache entry: {}", e))?;
    Ok(())
}

/// Clears all cached entries in `cache_dir`.
///
/// Returns the number of JSON cache files successfully removed. If any JSON
/// file cannot be deleted (locked, read-only, or other filesystem error) the
/// function returns `Err` describing the first failure so callers can inform
/// the user that residual cached artifacts remain.
pub fn clear_cache(cache_dir: &Path) -> Result<usize, String> {
    if !cache_dir.exists() {
        return Ok(0);
    }
    let mut count = 0;
    let entries = fs::read_dir(cache_dir).map_err(|e| {
        format!(
            "Failed to read cache directory {}: {}",
            cache_dir.display(),
            e
        )
    })?;
    for entry in entries.flatten() {
        let path = entry.path();
        let is_json = path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("json");
        if is_json {
            fs::remove_file(&path)
                .map_err(|e| format!("Failed to remove cache file {}: {}", path.display(), e))?;
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_cache_key() -> CacheKey {
        CacheKey {
            linter_version: "0.1.1".to_string(),
            toolchain: "rustc 1.86.0-nightly (2026-04-16)".to_string(),
            lint_flags: vec!["-D soroban_storage_in_loop".to_string()],
            package_args: vec!["--package".to_string(), "my-contract".to_string()],
            output_format: "text".to_string(),
            source_hash: "a1b2c3d4e5f6".to_string(),
            diff_scope: "all".to_string(),
            lintignore_hash: ABSENT_LINTIGNORE_HASH.to_string(),
        }
    }

    #[test]
    fn test_cache_key_deterministic() {
        let key1 = sample_cache_key();
        let key2 = sample_cache_key();
        assert_eq!(key1.compute_hash(), key2.compute_hash());
    }

    #[test]
    fn test_cache_key_invalidated_by_source_change() {
        let key1 = sample_cache_key();
        let mut key2 = sample_cache_key();
        key2.source_hash = "f6e5d4c3b2a1".to_string();
        assert_ne!(key1.compute_hash(), key2.compute_hash());
    }

    #[test]
    fn test_cache_key_invalidated_by_lint_levels_change() {
        let key1 = sample_cache_key();
        let mut key2 = sample_cache_key();
        key2.lint_flags = vec!["-W soroban_storage_in_loop".to_string()];
        assert_ne!(key1.compute_hash(), key2.compute_hash());
    }

    #[test]
    fn test_cache_key_invalidated_by_linter_version_change() {
        let key1 = sample_cache_key();
        let mut key2 = sample_cache_key();
        key2.linter_version = "0.1.2".to_string();
        assert_ne!(key1.compute_hash(), key2.compute_hash());
    }

    #[test]
    fn test_cache_key_invalidated_by_toolchain_change() {
        let key1 = sample_cache_key();
        let mut key2 = sample_cache_key();
        key2.toolchain = "rustc 1.87.0-nightly (2026-05-01)".to_string();
        assert_ne!(key1.compute_hash(), key2.compute_hash());
    }

    #[test]
    fn test_cache_key_invalidated_by_output_format_change() {
        let key1 = sample_cache_key();
        let mut key2 = sample_cache_key();
        key2.output_format = "json".to_string();
        assert_ne!(key1.compute_hash(), key2.compute_hash());
    }

    #[test]
    fn test_cache_key_invalidated_by_package_args_change() {
        let key1 = sample_cache_key();
        let mut key2 = sample_cache_key();
        key2.package_args = vec!["--workspace".to_string()];
        assert_ne!(key1.compute_hash(), key2.compute_hash());
    }

    #[test]
    fn test_cache_save_load_clear() {
        let tmp = tempfile::tempdir().unwrap();
        let cache_dir = tmp.path().join("cache");

        let key = sample_cache_key().compute_hash();
        let entry = CacheEntry {
            key: key.clone(),
            exit_code: 0,
            stdout: "all good\n".to_string(),
            stderr: "no issues\n".to_string(),
        };

        assert!(load_cache_entry(&cache_dir, &key).is_none());

        save_cache_entry(&cache_dir, &key, &entry).unwrap();

        let loaded = load_cache_entry(&cache_dir, &key).expect("entry should exist");
        assert_eq!(loaded, entry);

        let cleared = clear_cache(&cache_dir).unwrap();
        assert_eq!(cleared, 1);
        assert!(load_cache_entry(&cache_dir, &key).is_none());
    }

    #[test]
    fn test_save_cache_entry_then_load_cache_entry_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let cache_dir = tmp.path().join("cache");
        let entry = CacheEntry {
            key: "key".to_string(),
            exit_code: 3,
            stdout: "cached lint output\n".to_string(),
            stderr: "cached lint error\n".to_string(),
        };

        save_cache_entry(&cache_dir, "key", &entry).unwrap();
        let loaded = load_cache_entry(&cache_dir, "key").expect("saved entry should load");

        assert_eq!(loaded.exit_code, 3);
        assert_eq!(loaded.stdout, "cached lint output\n");
        assert_eq!(loaded.stderr, "cached lint error\n");
        assert_eq!(loaded, entry);
    }

    #[test]
    fn test_save_cache_entry_reports_create_dir_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let blocker = tmp.path().join("blocker");
        fs::write(&blocker, "not a directory").unwrap();
        let entry = CacheEntry {
            key: "k".to_string(),
            exit_code: 0,
            stdout: String::new(),
            stderr: String::new(),
        };

        let err = save_cache_entry(&blocker.join("cache"), "k", &entry).unwrap_err();
        assert!(
            err.starts_with("Failed to create cache directory"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn test_save_cache_entry_reports_write_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let cache_dir = tmp.path().join("cache");
        fs::create_dir_all(cache_dir.join("k.json")).unwrap();
        let entry = CacheEntry {
            key: "k".to_string(),
            exit_code: 0,
            stdout: String::new(),
            stderr: String::new(),
        };

        let err = save_cache_entry(&cache_dir, "k", &entry).unwrap_err();
        assert!(
            err.starts_with("Failed to write cache entry"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn test_compute_source_hash_changes_with_content() {
        let tmp = tempfile::tempdir().unwrap();
        let src_dir = tmp.path().join("src");
        fs::create_dir_all(&src_dir).unwrap();

        let main_rs = src_dir.join("main.rs");
        fs::write(&main_rs, "fn main() {}").unwrap();

        let hash1 = compute_source_hash(tmp.path(), None).unwrap();

        fs::write(&main_rs, "fn main() { let x = 1; }").unwrap();
        let hash2 = compute_source_hash(tmp.path(), None).unwrap();

        assert_ne!(hash1, hash2);
    }

    #[test]
    fn test_compute_source_hash_ignores_non_target_files() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("README.md"), "hello").unwrap();
        fs::write(tmp.path().join("data.txt"), "world").unwrap();

        let hash = compute_source_hash(tmp.path(), None).unwrap();
        // Should be the hash of an empty file set (same as empty dir)
        let tmp2 = tempfile::tempdir().unwrap();
        let hash2 = compute_source_hash(tmp2.path(), None).unwrap();
        assert_eq!(hash, hash2);
    }

    #[test]
    fn test_compute_source_hash_includes_cargo_toml() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("Cargo.toml"), "[package]").unwrap();

        let hash1 = compute_source_hash(tmp.path(), None).unwrap();

        fs::write(tmp.path().join("Cargo.toml"), "[package]\nname = \"foo\"").unwrap();
        let hash2 = compute_source_hash(tmp.path(), None).unwrap();

        assert_ne!(hash1, hash2);
    }

    #[test]
    fn test_compute_source_hash_includes_budget_toml() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("budget.toml"), "[lints]").unwrap();

        let hash1 = compute_source_hash(tmp.path(), None).unwrap();

        fs::write(tmp.path().join("budget.toml"), "[lints]\nfoo = \"bar\"").unwrap();
        let hash2 = compute_source_hash(tmp.path(), None).unwrap();

        assert_ne!(hash1, hash2);
    }

    #[test]
    fn test_compute_source_hash_empty_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let hash = compute_source_hash(tmp.path(), None).unwrap();
        assert_eq!(hash.len(), 16); // FNV-1a produces 16 hex chars
    }

    #[test]
    fn test_compute_source_hash_empty_dir_deterministic() {
        let empty_temp_dir = tempfile::tempdir().unwrap();
        let first = compute_source_hash(empty_temp_dir.path(), None);
        let second = compute_source_hash(empty_temp_dir.path(), None);

        assert_eq!(first, Ok("cbf29ce484222325".to_string()));
        assert_eq!(second, Ok("cbf29ce484222325".to_string()));
        assert_eq!(first, second);
    }

    #[test]
    fn test_get_cache_dir_default() {
        let dir = get_cache_dir(None);
        assert!(dir.ends_with("target/cost-lint-cache"));
    }

    #[test]
    fn test_get_cache_dir_default_exact_path() {
        let dir = get_cache_dir(None);
        assert_eq!(dir, PathBuf::from("./target/cost-lint-cache"));
    }

    #[test]
    fn test_get_cache_dir_custom_base() {
        let base = Path::new("/tmp/custom");
        let dir = get_cache_dir(Some(base));
        assert_eq!(dir, PathBuf::from("/tmp/custom/target/cost-lint-cache"));
    }

    #[test]
    fn test_get_cache_dir_explicit_base() {
        let dir = get_cache_dir(Some(Path::new("/tmp/base")));
        assert_eq!(dir, PathBuf::from("/tmp/base/target/cost-lint-cache"));
    }

    #[test]
    fn test_get_toolchain_version_returns_string() {
        // This will either return the actual version or "unknown-toolchain"
        let version = get_toolchain_version();
        assert!(!version.is_empty());
    }

    #[test]
    fn test_deterministic_hasher_new() {
        let hasher = DeterministicHasher::new();
        let hex = hasher.finish_hex();
        assert_eq!(hex.len(), 16);
    }

    #[test]
    fn test_deterministic_hasher_write_str() {
        let mut h1 = DeterministicHasher::new();
        h1.write_str("hello");

        let mut h2 = DeterministicHasher::new();
        h2.write_str("hello");

        assert_eq!(h1.finish_hex(), h2.finish_hex());
    }

    #[test]
    fn test_deterministic_hasher_write_bytes() {
        let mut h1 = DeterministicHasher::new();
        h1.write_bytes(b"hello");

        let mut h2 = DeterministicHasher::new();
        h2.write_str("hello");

        assert_eq!(h1.finish_hex(), h2.finish_hex());
    }

    #[test]
    fn test_deterministic_hasher_different_inputs() {
        let mut h1 = DeterministicHasher::new();
        h1.write_str("hello");

        let mut h2 = DeterministicHasher::new();
        h2.write_str("world");

        assert_ne!(h1.finish_hex(), h2.finish_hex());
    }

    #[test]
    fn test_deterministic_hasher_order_matters() {
        let mut h1 = DeterministicHasher::new();
        h1.write_str("ab");

        let mut h2 = DeterministicHasher::new();
        h2.write_str("ba");

        assert_ne!(h1.finish_hex(), h2.finish_hex());
    }

    #[test]
    fn test_deterministic_hasher_new_seeds_the_offset_basis() {
        // #1170 boundary case: `new` takes no arguments, so the claim it pins is
        // the seed itself. The length-only test above passes for any 16-hex
        // value, so the exact FNV-1a offset basis is asserted here: re-seeding
        // `new` silently changes every cache key on disk.
        let fresh = DeterministicHasher::new();
        assert_eq!(fresh.finish_hex(), "cbf29ce484222325");
        assert_eq!(
            DeterministicHasher::new().finish_hex(),
            fresh.finish_hex(),
            "new() must be value-deterministic across calls"
        );

        // `Default` is derived, so it seeds zero, not the offset basis. The two
        // constructors are deliberately different values; if `new` ever becomes
        // `Default::default()` every cached entry filename changes.
        assert_eq!(
            DeterministicHasher::default().finish_hex(),
            "0000000000000000"
        );
        assert_ne!(
            DeterministicHasher::default().finish_hex(),
            fresh.finish_hex(),
            "new() must not collapse to the derived Default seed"
        );

        // Non-boundary case: a representative lint-name input moves the state.
        let mut written = DeterministicHasher::new();
        written.write_str("soroban_storage_in_loop");
        assert_ne!(written.finish_hex(), fresh.finish_hex());
    }

    #[test]
    fn test_deterministic_hasher_write_str_empty_input_is_identity() {
        // #1172 boundary case: the empty string must complete without panicking
        // and must not touch the state, because `CacheKey::compute_hash` emits
        // literal separators between fields and empty field values. If an empty
        // write were counted as one round, two keys differing only in an empty
        // `Vec` field would collide.
        let baseline = DeterministicHasher::new().finish_hex();

        let mut empty = DeterministicHasher::new();
        empty.write_str("");
        assert_eq!(empty.finish_hex(), baseline);

        let mut repeated = DeterministicHasher::new();
        for _ in 0..8 {
            repeated.write_str("");
        }
        assert_eq!(repeated.finish_hex(), baseline);

        // Non-boundary case: `write_str` is exactly `write_bytes` over the
        // UTF-8 encoding, so the two entry points stay interchangeable.
        let mut via_str = DeterministicHasher::new();
        via_str.write_str("budget.toml");
        let mut via_bytes = DeterministicHasher::new();
        via_bytes.write_bytes(b"budget.toml");
        assert_eq!(via_str.finish_hex(), via_bytes.finish_hex());

        // A NUL byte is data, not a terminator: it must move the state away
        // from the empty-input boundary.
        let mut with_nul = DeterministicHasher::new();
        with_nul.write_str("\0");
        assert_ne!(with_nul.finish_hex(), baseline);
    }

    #[test]
    fn test_cache_key_hash_contains_all_fields() {
        let key1 = CacheKey {
            linter_version: "1.0.0".to_string(),
            toolchain: "tc".to_string(),
            lint_flags: vec!["-A foo".to_string()],
            package_args: vec!["--workspace".to_string()],
            output_format: "text".to_string(),
            source_hash: "abc".to_string(),
            diff_scope: "all".to_string(),
            lintignore_hash: ABSENT_LINTIGNORE_HASH.to_string(),
        };
        let key2 = CacheKey {
            linter_version: "1.0.1".to_string(),
            ..key1.clone()
        };
        assert_ne!(key1.compute_hash(), key2.compute_hash());
    }

    #[test]
    fn test_cache_save_load_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let cache_dir = tmp.path().join("cache");
        let key_hash = "testkey123".to_string();

        let entry = CacheEntry {
            key: key_hash.clone(),
            exit_code: 42,
            stdout: "test output".to_string(),
            stderr: "test error".to_string(),
        };

        save_cache_entry(&cache_dir, &key_hash, &entry).unwrap();
        let loaded = load_cache_entry(&cache_dir, &key_hash).unwrap();
        assert_eq!(loaded, entry);
    }

    #[test]
    fn test_cache_save_load_with_empty_strings() {
        let tmp = tempfile::tempdir().unwrap();
        let cache_dir = tmp.path().join("cache");
        let key_hash = "emptykey".to_string();

        let entry = CacheEntry {
            key: key_hash.clone(),
            exit_code: 0,
            stdout: String::new(),
            stderr: String::new(),
        };

        save_cache_entry(&cache_dir, &key_hash, &entry).unwrap();
        let loaded = load_cache_entry(&cache_dir, &key_hash).unwrap();
        assert_eq!(loaded, entry);
    }

    #[test]
    fn test_clear_cache_removes_non_json_files() {
        let tmp = tempfile::tempdir().unwrap();
        let cache_dir = tmp.path().join("cache");
        fs::create_dir_all(&cache_dir).unwrap();

        // Create a JSON file (should be removed)
        fs::write(cache_dir.join("entry.json"), "{}").unwrap();
        // Create a non-JSON file (should be kept)
        fs::write(cache_dir.join("readme.txt"), "hello").unwrap();

        let count = clear_cache(&cache_dir).unwrap();
        assert_eq!(count, 1);
        assert!(!cache_dir.join("entry.json").exists());
        assert!(cache_dir.join("readme.txt").exists());
    }

    #[test]
    fn test_clear_cache_nonexistent_dir() {
        let dir = Path::new("/nonexistent/path/to/cache");
        let count = clear_cache(dir).unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn test_clear_cache_empty_dir_returns_ok_zero() {
        let empty_temp_dir = tempfile::tempdir().unwrap();
        assert_eq!(clear_cache(empty_temp_dir.path()), Ok(0));
    }

    #[test]
    fn test_clear_cache_unlistable_dir_is_error() {
        let tmp = tempfile::tempdir().unwrap();
        // A file where a directory is expected exists but cannot be listed.
        let not_a_dir = tmp.path().join("cache-is-a-file");
        fs::write(&not_a_dir, "x").unwrap();
        let err = clear_cache(&not_a_dir).unwrap_err();
        assert!(
            err.contains("Failed to read cache directory")
                && err.contains(&not_a_dir.display().to_string()),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn test_load_cache_entry_nonexistent() {
        let tmp = tempfile::tempdir().unwrap();
        let result = load_cache_entry(tmp.path(), "nonexistent");
        assert!(result.is_none());
    }

    #[test]
    fn test_load_cache_entry_missing_dir_returns_none_without_creating_dir() {
        let missing_dir = Path::new("/nonexistent/cache");
        assert!(!missing_dir.exists());
        assert_eq!(load_cache_entry(missing_dir, "key"), None);
        assert!(!missing_dir.exists());

        // Also check a writable parent so a regression that calls create_dir_all
        // inside load_cache_entry would actually create the directory and fail.
        let tmp = tempfile::tempdir().unwrap();
        let uncreated_dir = tmp.path().join("nonexistent").join("cache");
        assert!(!uncreated_dir.exists());
        assert_eq!(load_cache_entry(&uncreated_dir, "key"), None);
        assert!(!uncreated_dir.exists());
    }

    #[test]
    fn test_load_cache_entry_corrupt_json() {
        let tmp = tempfile::tempdir().unwrap();
        let cache_dir = tmp.path().join("cache");
        fs::create_dir_all(&cache_dir).unwrap();
        fs::write(cache_dir.join("corrupt.json"), "not valid json {{{").unwrap();

        let result = load_cache_entry(&cache_dir, "corrupt");
        assert!(result.is_none());
    }

    #[test]
    fn test_cache_key_with_empty_fields() {
        let key = CacheKey {
            linter_version: String::new(),
            toolchain: String::new(),
            lint_flags: vec![],
            package_args: vec![],
            output_format: String::new(),
            source_hash: String::new(),
            diff_scope: "all".to_string(),
            lintignore_hash: ABSENT_LINTIGNORE_HASH.to_string(),
        };
        let hash = key.compute_hash();
        assert_eq!(hash.len(), 16);
    }

    #[test]
    fn test_cache_key_with_many_lint_flags() {
        let mut key = CacheKey {
            linter_version: "1.0.0".to_string(),
            toolchain: "tc".to_string(),
            lint_flags: vec![],
            package_args: vec![],
            output_format: "text".to_string(),
            source_hash: "abc".to_string(),
            diff_scope: "all".to_string(),
            lintignore_hash: ABSENT_LINTIGNORE_HASH.to_string(),
        };
        let hash1 = key.compute_hash();

        key.lint_flags = vec![
            "-A foo".to_string(),
            "-W bar".to_string(),
            "-D baz".to_string(),
        ];
        let hash2 = key.compute_hash();

        assert_ne!(hash1, hash2);
    }
}
