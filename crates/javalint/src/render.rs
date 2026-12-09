use std::io::IsTerminal;
use std::path::Path;

use javalint_core::Violation;

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const RED: &str = "\x1b[31m";
const YELLOW: &str = "\x1b[33m";

pub struct Stylish {
    color: bool,
}

impl Stylish {
    pub fn new() -> Self {
        Self {
            color: std::io::stdout().is_terminal(),
        }
    }

    fn paint(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("{code}{text}{RESET}")
        } else {
            text.to_string()
        }
    }

    /// Renders all violations grouped by file, then a summary line.
    /// Returns (errors, warnings).
    pub fn render(&self, results: &[(&Path, Vec<Violation>)]) -> (usize, usize) {
        let mut errors = 0;
        let mut warnings = 0;

        for (path, violations) in results {
            println!("{}", self.paint(BOLD, &path.display().to_string()));
            for v in violations {
                let (label, color) = match v.severity {
                    javalint_core::Severity::Error => ("error", RED),
                    javalint_core::Severity::Warning => ("warning", YELLOW),
                };
                if v.severity == javalint_core::Severity::Error {
                    errors += 1;
                } else {
                    warnings += 1;
                }
                println!(
                    "  {:>4}:{:<4} {} {} {}",
                    v.line,
                    v.col,
                    self.paint(color, label),
                    v.message,
                    self.paint(DIM, v.rule_id),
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
            println!("{}", self.paint(BOLD, &summary));
        }

        (errors, warnings)
    }
}
