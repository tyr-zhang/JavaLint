use std::collections::HashMap;
use std::sync::Arc;

use javalint_java::{first_error_node, walk, ParsedFile, SourceFile};

use crate::rule::{convert_findings, Pass, Rule, RuleContext, RuleSettings};
use crate::suppression;
use crate::violation::Violation;

/// Node-driven checking engine: a single traversal per file, dispatching
/// every enabled rule that subscribes to the current node kind (ruff-style),
/// plus one pass per `File` rule.
pub struct Engine {
    rules: Vec<Arc<dyn Rule>>,
    by_kind: HashMap<&'static str, Vec<usize>>,
    file_rules: Vec<usize>,
}

impl Engine {
    pub fn new(rules: Vec<Arc<dyn Rule>>) -> Self {
        let mut by_kind: HashMap<&'static str, Vec<usize>> = HashMap::new();
        let mut file_rules = Vec::new();
        for (i, rule) in rules.iter().enumerate() {
            match rule.pass() {
                Pass::Nodes(kinds) => {
                    for kind in kinds {
                        by_kind.entry(kind).or_default().push(i);
                    }
                }
                Pass::File => file_rules.push(i),
            }
        }
        Self {
            rules,
            by_kind,
            file_rules,
        }
    }

    pub fn rule_count(&self) -> usize {
        self.rules.len()
    }

    /// Runs every enabled rule over one parsed file and returns the sorted,
    /// suppression-filtered violations.
    pub fn run(
        &self,
        source: &SourceFile,
        parsed: &ParsedFile,
        settings: &HashMap<&'static str, RuleSettings>,
    ) -> Vec<Violation> {
        let mut violations = Vec::new();

        for &i in &self.file_rules {
            let rule: &dyn Rule = self.rules[i].as_ref();
            let Some(rs) = settings.get(rule.meta().id) else {
                continue;
            };
            let ctx = RuleContext {
                source,
                tree: &parsed.tree,
                node: None,
                settings: rs,
            };
            violations.extend(convert_findings(rule, source, rs, rule.check(&ctx)));
        }

        {
            let by_kind = &self.by_kind;
            let rules = &self.rules;
            walk(parsed.tree.root_node(), &mut |node| {
                if let Some(indices) = by_kind.get(node.kind()) {
                    for &i in indices {
                        let rule: &dyn Rule = rules[i].as_ref();
                        let Some(rs) = settings.get(rule.meta().id) else {
                            continue;
                        };
                        let ctx = RuleContext {
                            source,
                            tree: &parsed.tree,
                            node: Some(node),
                            settings: rs,
                        };
                        violations.extend(convert_findings(rule, source, rs, rule.check(&ctx)));
                    }
                }
            });
        }

        // Parse errors become a syntax-error violation, not a tool error
        // (glossary: Parse Error); the rest of the run continues.
        if parsed.has_error {
            if let Some(err) = first_error_node(&parsed.tree) {
                let (line, col) = source.line_col(err.start_byte());
                let (end_line, end_col) = source.line_col(err.end_byte());
                violations.push(Violation {
                    rule_id: "syntax-error",
                    category: None,
                    severity: crate::rule::Severity::Error,
                    message: "This file does not parse as Java.".to_string(),
                    line,
                    col,
                    end_line,
                    end_col,
                });
            }
        }

        let suppressions = suppression::extract(&parsed.tree, &source.text);
        violations.retain(|v| !suppressions.suppresses(v));
        violations.sort_by(|a, b| (a.line, a.col, a.rule_id).cmp(&(b.line, b.col, b.rule_id)));
        violations
    }
}
