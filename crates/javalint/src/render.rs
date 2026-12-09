use std::io::IsTerminal;
use std::path::Path;

use javalint_core::Violation;
use serde_json::json;

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const RED: &str = "\x1b[31m";
const YELLOW: &str = "\x1b[33m";

/// Aggregate result of a full run, shared by all renderers.
pub struct Summary {
    pub files_checked: usize,
    pub errors: usize,
    pub warnings: usize,
}

impl Summary {
    pub fn total(&self) -> usize {
        self.errors + self.warnings
    }
}

fn severity_label(severity: javalint_core::Severity) -> (&'static str, &'static str) {
    match severity {
        javalint_core::Severity::Error => ("error", RED),
        javalint_core::Severity::Warning => ("warning", YELLOW),
    }
}

/// Human-friendly default output. Returns (errors, warnings).
pub fn stylish(results: &[(&Path, Vec<Violation>)]) -> (usize, usize) {
    let color = std::io::stdout().is_terminal();
    let paint = |code: &str, text: &str| -> String {
        if color {
            format!("{code}{text}{RESET}")
        } else {
            text.to_string()
        }
    };

    let mut errors = 0;
    let mut warnings = 0;

    for (path, violations) in results {
        println!("{}", paint(BOLD, &path.display().to_string()));
        for v in violations {
            let (label, color) = severity_label(v.severity);
            if v.severity == javalint_core::Severity::Error {
                errors += 1;
            } else {
                warnings += 1;
            }
            println!(
                "  {:>4}:{:<4} {} {} {}",
                v.line,
                v.col,
                paint(color, label),
                v.message,
                paint(DIM, v.rule_id),
            );
        }
        println!();
    }

    if errors + warnings > 0 {
        let summary = format!(
            "✖ {} problem{} ({} error{}, {} warning{})",
            errors + warnings,
            if errors + warnings == 1 { "" } else { "s" },
            errors,
            if errors == 1 { "" } else { "s" },
            warnings,
            if warnings == 1 { "" } else { "s" },
        );
        println!("{}", paint(BOLD, &summary));
    }

    (errors, warnings)
}

/// Machine-readable JSON.
pub fn json(results: &[(&Path, Vec<Violation>)], summary: &Summary) {
    let files: Vec<_> = results
        .iter()
        .map(|(path, violations)| {
            json!({
                "path": path.display().to_string(),
                "violations": violations,
            })
        })
        .collect();
    let doc = json!({
        "files": files,
        "summary": {
            "files_checked": summary.files_checked,
            "violations": summary.total(),
            "errors": summary.errors,
            "warnings": summary.warnings,
        },
    });
    println!("{doc}");
}

/// SARIF 2.1.0 for GitHub code scanning and other consumers.
pub fn sarif(results: &[(&Path, Vec<Violation>)], rules: &[&'static javalint_core::RuleMeta]) {
    let rule_entries: Vec<_> = rules
        .iter()
        .map(|meta| {
            json!({
                "id": meta.id,
                "shortDescription": {"text": meta.description},
                "defaultConfiguration": {"level": meta.default_severity.label()},
                "properties": {"category": meta.category.name()},
            })
        })
        .collect();

    let results_json: Vec<_> = results
        .iter()
        .flat_map(|(path, violations)| {
            violations.iter().map(move |v| {
                json!({
                    "ruleId": v.rule_id,
                    "level": v.severity.label(),
                    "message": {"text": v.message},
                    "locations": [{
                        "physicalLocation": {
                            "artifactLocation": {"uri": path.display().to_string()},
                            "region": {
                                "startLine": v.line,
                                "startColumn": v.col,
                                "endLine": v.end_line,
                                "endColumn": v.end_col,
                            },
                        }
                    }],
                })
            })
        })
        .collect();

    let doc = json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": "javalint",
                    "version": env!("CARGO_PKG_VERSION"),
                    "informationUri": "https://github.com/tyrzhang/JavaLint",
                    "rules": rule_entries,
                }
            },
            "results": results_json,
        }],
    });
    println!("{doc}");
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Checkstyle XML: the de-facto CI/IDE interchange format.
pub fn checkstyle(results: &[(&Path, Vec<Violation>)]) {
    println!(r#"<checkstyle version="{}">"#, env!("CARGO_PKG_VERSION"));
    for (path, violations) in results {
        println!(
            r#"  <file name="{}">"#,
            xml_escape(&path.display().to_string())
        );
        for v in violations {
            println!(
                r#"    <error line="{}" column="{}" severity="{}" message="{}" source="javalint.{}"/>"#,
                v.line,
                v.col,
                v.severity.label(),
                xml_escape(&v.message),
                v.rule_id,
            );
        }
        println!("  </file>");
    }
    println!("</checkstyle>");
}
