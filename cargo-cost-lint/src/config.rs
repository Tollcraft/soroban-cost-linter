//! Loading and validation of the linter's `budget.toml` configuration.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::error::LinterResult;

#[derive(Deserialize, Debug, Default, Clone, PartialEq, Eq)]
/// Lint-level overrides loaded from a budget configuration file.
pub struct BudgetConfig {
    /// Optional map of lint names to their `allow`, `warn`, or `deny` level.
    pub lints: Option<HashMap<String, String>>,
}

pub fn normalize_lint_name(name: &str) -> String {
    name.trim().to_ascii_lowercase().replace('-', "_")
}

impl BudgetConfig {
    /// Reads and parses `path` into a `BudgetConfig`, validating that every
    /// configured lint name is one of `known_lints` and every level is one
    /// of `allow`/`warn`/`deny`. This is the single canonical entry point
    /// for loading a `budget.toml` — the file may be read from anywhere on
    /// disk, but always goes through this same validation.
    pub fn from_file_validated(path: &Path, known_lints: &[&str]) -> LinterResult<Self> {
        let path_display = path.display();
        let content = fs::read_to_string(path)
            .map_err(|e| format!("Error: Failed to read {}: {}", path_display, e))?;
        let mut config: BudgetConfig = toml::from_str(&content)
            .map_err(|e| format!("Error: Failed to parse {}: {}", path_display, e))?;

        if let Some(lints) = &mut config.lints {
            let normalized_lints: HashMap<String, String> = lints
                .drain()
                .map(|(k, v)| (normalize_lint_name(&k), v))
                .collect();
            *lints = normalized_lints;

            for (lint, level) in lints {
                if !known_lints.contains(&lint.as_str()) {
                    return Err(format!(
                        "Error: Unknown lint name '{}' in {}. Valid lints: {}",
                        lint,
                        path_display,
                        known_lints.join(", ")
                    )
                    .into());
                }
                if !matches!(level.as_str(), "allow" | "warn" | "deny") {
                    return Err(format!(
                        "Error: Unknown lint level '{}' for '{}' in {}. Valid levels are allow, warn, and deny.",
                        level, lint, path_display
                    ).into());
                }
            }
        }

        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;

    use tempfile::tempdir;

    use super::*;
    const KNOWN_LINTS: &[&str] = &[
        "soroban_storage_in_loop",
        "redundant_env_clone",
        "redundant_address_clone",
    ];

    fn write_file(path: &Path, contents: &str) {
        let mut f = File::create(path).unwrap();
        f.write_all(contents.as_bytes()).unwrap();
    }

    #[test]
    fn default_config_has_no_lints() {
        let config = BudgetConfig::default();
        assert!(config.lints.is_none());
    }

    #[test]
    fn from_file_validated_returns_error_for_missing_file() {
        let dir = tempdir().unwrap();
        let missing = dir.path().join("nonexistent.toml");
        let result = BudgetConfig::from_file_validated(&missing, KNOWN_LINTS);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Failed to read"));
    }

    #[test]
    fn from_file_validated_returns_error_for_malformed_toml() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("budget.toml");
        write_file(&path, "this is not valid toml [[[");
        let result = BudgetConfig::from_file_validated(&path, KNOWN_LINTS);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Failed to parse"));
    }

    #[test]
    fn from_file_validated_parses_valid_toml() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("budget.toml");
        write_file(
            &path,
            r#"[lints]
soroban_storage_in_loop = "deny"
"#,
        );
        let config = BudgetConfig::from_file_validated(&path, KNOWN_LINTS).unwrap();
        let lints = config.lints.as_ref().expect("lints should be present");
        assert_eq!(
            lints.get("soroban_storage_in_loop").map(|s| s.as_str()),
            Some("deny")
        );
    }

    #[test]
    fn from_file_validated_handles_empty_file() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("budget.toml");
        write_file(&path, "");
        let config = BudgetConfig::from_file_validated(&path, KNOWN_LINTS).unwrap();
        assert!(config.lints.is_none());
    }

    #[test]
    fn empty_config_file_equals_default_budget_config() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("budget.toml");
        write_file(&path, "");

        let config = BudgetConfig::from_file_validated(&path, KNOWN_LINTS).unwrap();
        assert_eq!(config, BudgetConfig::default());
        assert_eq!(config.lints, None);
    }

    #[test]
    fn from_file_validated_rejects_unknown_lint_name() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("budget.toml");
        write_file(&path, "[lints]\nnot_a_real_lint = \"deny\"\n");
        let result = BudgetConfig::from_file_validated(&path, KNOWN_LINTS);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Unknown lint name")
        );
    }

    #[test]
    fn from_file_validated_rejects_unknown_level() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("budget.toml");
        write_file(&path, "[lints]\nsoroban_storage_in_loop = \"oops\"\n");
        let result = BudgetConfig::from_file_validated(&path, KNOWN_LINTS);
        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Unknown lint level")
        );
    }

    #[test]
    fn from_file_validated_ignores_unknown_sections() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("budget.toml");
        write_file(
            &path,
            r#"network = "testnet"
source = "alice"

[margin]
cpu_margin    = 1.50
memory_margin = 1.25
read_margin   = 2.00
write_margin  = 3.00

[scenarios.full_workflow]
package = "amm-pool-contract"
functions = ["deposit", "swap", "withdraw"]

[functions.do_expensive_work]
args = ["--n", "10000"]
cpu_limit = 5000000
read_limit = 5000
write_limit = 1000

[lints]
soroban_storage_in_loop = "deny"
"#,
        );
        let config = BudgetConfig::from_file_validated(&path, KNOWN_LINTS).unwrap();
        let lints = config.lints.expect("lints should be present");
        assert_eq!(
            lints.get("soroban_storage_in_loop").map(|s| s.as_str()),
            Some("deny")
        );
    }

    #[test]
    fn from_file_validated_works_without_lints_section() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("budget.toml");
        write_file(
            &path,
            r#"network = "testnet"
source = "alice"

[margin]
cpu_margin    = 1.50
memory_margin = 1.25
read_margin   = 2.00
write_margin  = 3.00

[scenarios.full_workflow]
package = "amm-pool-contract"
functions = ["deposit", "swap", "withdraw"]
"#,
        );
        let config = BudgetConfig::from_file_validated(&path, KNOWN_LINTS).unwrap();
        assert!(config.lints.is_none());
    }

    #[test]
    fn from_file_validated_does_not_parse_obsolete_budget_wrapper_table() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("budget.toml");
        write_file(
            &path,
            r#"[budget]
lints = { "soroban_storage_in_loop" = "deny" }
"#,
        );
        let config = BudgetConfig::from_file_validated(&path, KNOWN_LINTS).unwrap();
        assert!(
            config.lints.is_none(),
            "obsolete [budget] wrapper schema should not be parsed as top-level [lints]"
        );
    }

    #[test]
    fn from_file_validated_rejects_forbid_level() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("budget.toml");
        write_file(&path, "[lints]\nsoroban_storage_in_loop = \"forbid\"\n");
        let result = BudgetConfig::from_file_validated(&path, KNOWN_LINTS);
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("Unknown lint level 'forbid'"), "{err}");
        assert!(err.contains("allow, warn, and deny"), "{err}");
    }

    #[test]
    fn from_file_validated_empty_path_reports_read_error() {
        // #1168 boundary case. The issue names `parse_config` in
        // `cargo-cost-lint/src/budget_config.rs`, which was deleted in #941;
        // `from_file_validated` is its surviving canonical entry point, so the
        // `Path::new("")` boundary is pinned here. An empty path is a read
        // failure, not the zero value: the loader surfaces the error instead of
        // defaulting, which is what keeps an unusable `--config` visible.
        let result = BudgetConfig::from_file_validated(Path::new(""), KNOWN_LINTS);
        let err = result.unwrap_err().to_string();
        assert!(err.contains("Failed to read"), "unexpected error: {err}");

        // Non-boundary case: a representative file with one override parses and
        // is not the zero value.
        let dir = tempdir().unwrap();
        let path = dir.path().join("budget.toml");
        write_file(&path, "[lints]\nsoroban_storage_in_loop = \"warn\"\n");
        let config = BudgetConfig::from_file_validated(&path, KNOWN_LINTS).unwrap();
        assert_eq!(
            config
                .lints
                .as_ref()
                .and_then(|lints| lints.get("soroban_storage_in_loop"))
                .map(String::as_str),
            Some("warn")
        );
        assert_ne!(config, BudgetConfig::default());
    }

    #[test]
    fn empty_config_document_is_the_zero_value_and_invalid_toml_errors() {
        // #1169 boundary case. `parse_config_str` was deleted with
        // `budget_config.rs` in #941; the string boundary now lives in the
        // `BudgetConfig` deserialization that `from_file_validated` performs.
        // An empty document yields the type's zero value, so a config file that
        // exists but says nothing can never invent lint overrides.
        assert_eq!(
            toml::from_str::<BudgetConfig>("").unwrap(),
            BudgetConfig::default()
        );
        assert!(toml::from_str::<BudgetConfig>("").unwrap().lints.is_none());
        // Whitespace is still "says nothing", including through the file path.
        let dir = tempdir().unwrap();
        let blank = dir.path().join("budget.toml");
        write_file(&blank, "   \n\t\n");
        assert_eq!(
            BudgetConfig::from_file_validated(&blank, KNOWN_LINTS).unwrap(),
            BudgetConfig::default()
        );

        // Non-boundary case: a representative document carries its override.
        let configured: BudgetConfig =
            toml::from_str("[lints]\nsoroban_storage_in_loop = \"deny\"\n").unwrap();
        assert_eq!(
            configured
                .lints
                .as_ref()
                .and_then(|lints| lints.get("soroban_storage_in_loop"))
                .map(String::as_str),
            Some("deny")
        );
        assert_ne!(configured, BudgetConfig::default());

        // Malformed input is an error rather than a silent fallback to the zero
        // value: the strictness #941 introduced when the lenient
        // `parse_config_str` was removed.
        assert!(toml::from_str::<BudgetConfig>("this is not valid toml [[[").is_err());
        let broken = dir.path().join("broken.toml");
        write_file(&broken, "[lints\nsoroban_storage_in_loop = \"deny\"");
        assert!(BudgetConfig::from_file_validated(&broken, KNOWN_LINTS).is_err());
    }
}
