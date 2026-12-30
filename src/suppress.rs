//! Inline diagnostic suppressions via `// javalint:ignore <rule-id>`.
//!
//! Supported forms (end-of-line or on the line immediately preceding the finding):
//! - `// javalint:ignore rule-a`
//! - `// javalint:ignore rule-a, rule-b -- reason`
//! - `// javalint:ignore-all`
//!
//! To prevent AI agents from silently bypassing hard error gates, error-level
//! diagnostics are NOT suppressed unless `lint.allow_ignore_errors = true`.

use std::collections::{HashMap, HashSet};

use crate::diagnostic::{Diagnostic, Severity};
use crate::source::SourceFile;

#[derive(Debug, Default)]
pub struct Suppressions {
    /// 1-based line number -> suppressed rule ids (empty means all rules).
    by_line: HashMap<usize, RuleFilter>,
}

#[derive(Debug)]
enum RuleFilter {
    All,
    Rules(HashSet<String>),
}

impl Suppressions {
    pub fn parse(source: &SourceFile) -> Self {
        let mut by_line: HashMap<usize, RuleFilter> = HashMap::new();
        for line_num in 1..=source.line_count() {
            let line = source.line_text(line_num);
            let Some(idx) = find_line_comment(line) else {
                continue;
            };
            let code_before = line[..idx].trim();
            let comment = line[idx + 2..].trim();
            let filter = if comment.starts_with("javalint:ignore-all") {
                Some(RuleFilter::All)
            } else if let Some(rest) = comment.strip_prefix("javalint:ignore") {
                // Must be followed by whitespace or end-of-comment.
                if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
                    continue;
                }
                // Strip optional `-- reason` explanation.
                let ids_part = rest.split("--").next().unwrap_or(rest).trim();
                let ids: HashSet<String> = ids_part
                    .split([',', ' ', '\t'])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                if ids.is_empty() {
                    Some(RuleFilter::All)
                } else {
                    Some(RuleFilter::Rules(ids))
                }
            } else {
                None
            };

            if let Some(filter) = filter {
                // End-of-line comment applies to the same line; standalone comment applies to the next line.
                let target_line = if code_before.is_empty() {
                    line_num + 1
                } else {
                    line_num
                };
                merge_filter(&mut by_line, target_line, filter);
            }
        }
        Self { by_line }
    }

    pub fn is_suppressed(&self, diagnostic: &Diagnostic, allow_ignore_errors: bool) -> bool {
        if diagnostic.severity == Severity::Error && !allow_ignore_errors {
            return false;
        }
        let Some(filter) = self.by_line.get(&diagnostic.line) else {
            return false;
        };
        match filter {
            RuleFilter::All => true,
            RuleFilter::Rules(ids) => ids.contains(&diagnostic.rule),
        }
    }
}

/// Locate the start byte of a `//` line comment outside of string/char literals.
pub fn find_line_comment(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut in_double = false;
    let mut in_single = false;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if in_double || in_single => {
                i += 2;
                continue;
            }
            b'"' if !in_single => in_double = !in_double,
            b'\'' if !in_double => in_single = !in_single,
            b'/' if !in_double && !in_single && i + 1 < bytes.len() && bytes[i + 1] == b'/' => {
                return Some(i);
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn merge_filter(map: &mut HashMap<usize, RuleFilter>, line: usize, incoming: RuleFilter) {
    match (map.get_mut(&line), incoming) {
        (Some(RuleFilter::All), _) => {}
        (Some(existing), RuleFilter::All) => *existing = RuleFilter::All,
        (Some(RuleFilter::Rules(existing)), RuleFilter::Rules(more)) => existing.extend(more),
        (None, filter) => {
            map.insert(line, filter);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Phase;

    #[test]
    fn suppresses_same_line_and_next_line_warnings() {
        let src = concat!(
            "class A {\n",
            "  void f() {\n",
            "    // javalint:ignore system-out-print -- CLI output\n",
            "    System.out.println(1);\n",
            "    System.out.println(2); // javalint:ignore system-out-print\n",
            "  }\n",
            "}\n",
        );
        let source = SourceFile::new("A.java".into(), src.into());
        let sup = Suppressions::parse(&source);
        let d4 = Diagnostic::new(
            Phase::Lint,
            None,
            4,
            5,
            Severity::Warning,
            "system-out-print",
            "msg",
        );
        let d5 = Diagnostic::new(
            Phase::Lint,
            None,
            5,
            5,
            Severity::Warning,
            "system-out-print",
            "msg",
        );
        let err = Diagnostic::new(
            Phase::Lint,
            None,
            4,
            5,
            Severity::Error,
            "system-out-print",
            "msg",
        );
        assert!(sup.is_suppressed(&d4, false));
        assert!(sup.is_suppressed(&d5, false));
        assert!(!sup.is_suppressed(&err, false));
        assert!(sup.is_suppressed(&err, true));
    }
}
