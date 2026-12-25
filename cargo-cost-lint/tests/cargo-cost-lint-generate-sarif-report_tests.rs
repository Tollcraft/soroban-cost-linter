//! Boundary and representative-input coverage for
//! `output_formatters::generate_sarif_report`.

// Minimal stubs required by output_formatters.rs when it is compiled in
// isolation via `#[path]`.
#[allow(dead_code)]
mod error {
    pub type LinterResult<T> = Result<T, LinterError>;

    #[derive(Debug)]
    pub enum LinterError {
        Io(std::io::Error),
        Other(String),
    }

    impl From<std::io::Error> for LinterError {
        fn from(e: std::io::Error) -> Self {
            LinterError::Io(e)
        }
    }

    impl std::fmt::Display for LinterError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                LinterError::Io(e) => write!(f, "{e}"),
                LinterError::Other(s) => write!(f, "{s}"),
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
enum ColorChoice {
    Auto,
}

#[derive(Debug)]
#[allow(dead_code)]
struct Cli {
    config: Option<String>,
    list_lints: bool,
    explain: Option<String>,
    format: output_formatters::OutputFormat,
    quiet: bool,
    verbose: bool,
    allow: Vec<String>,
    warn: Vec<String>,
    deny: Vec<String>,
    package: Vec<String>,
    workspace: bool,
    no_cache: bool,
    clear_cache: bool,
    color: ColorChoice,
    diff_only: bool,
}

#[path = "../src/output_formatters.rs"]
#[allow(dead_code)]
mod output_formatters;

use output_formatters::{LintFinding, Span, generate_sarif_report};

#[test]
fn generate_sarif_report_boundary_empty_findings_returns_empty_results() {
    let report = generate_sarif_report(&[], &[]);
    let value: serde_json::Value = serde_json::from_str(&report).unwrap();

    assert_eq!(value["version"], "2.1.0");
    assert_eq!(value["runs"][0]["results"].as_array().unwrap().len(), 0);
}

#[test]
fn generate_sarif_report_representative_non_boundary_input() {
    let findings = vec![LintFinding {
        name: "test_lint".to_string(),
        level: "warning".to_string(),
        file: "src/lib.rs".to_string(),
        span: Span {
            line_start: 12,
            line_end: 12,
            column_start: 3,
            column_end: 9,
        },
        message: "representative finding".to_string(),
        help: None,
        suggestion: None,
    }];

    let report = generate_sarif_report(&findings, &[("test_lint", "Test lint")]);
    let value: serde_json::Value = serde_json::from_str(&report).unwrap();

    assert_eq!(value["runs"][0]["results"][0]["ruleId"], "test_lint");
    assert_eq!(value["runs"][0]["results"][0]["level"], "warning");
    assert_eq!(
        value["runs"][0]["results"][0]["message"]["text"],
        "representative finding"
    );
}
