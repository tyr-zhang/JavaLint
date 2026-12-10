use std::ops::Range;

use serde::{Deserialize, Serialize};
use tree_sitter::{Node, Tree};

use javalint_java::SourceFile;

use crate::violation::Violation;

/// A rule's configured weight. `off` exists only at the configuration layer
/// (to disable a rule); violations are always warning or error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Warning,
    Error,
}

impl Severity {
    pub fn label(&self) -> &'static str {
        match self {
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }
}

/// The five rule families. Categories group rules for documentation and
/// batch selection; they never appear inside a rule ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Naming,
    Style,
    Design,
    Errorprone,
    Unused,
    Security,
    Custom,
}

impl Category {
    pub fn name(&self) -> &'static str {
        match self {
            Category::Naming => "naming",
            Category::Style => "style",
            Category::Design => "design",
            Category::Errorprone => "errorprone",
            Category::Unused => "unused",
            Category::Security => "security",
            Category::Custom => "custom",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "naming" => Some(Category::Naming),
            "style" => Some(Category::Style),
            "design" => Some(Category::Design),
            "errorprone" => Some(Category::Errorprone),
            "unused" => Some(Category::Unused),
            "security" => Some(Category::Security),
            "custom" => Some(Category::Custom),
            _ => None,
        }
    }
}

/// Static, per-rule metadata.
pub struct RuleMeta {
    pub id: &'static str,
    pub category: Category,
    pub default_severity: Severity,
    pub description: &'static str,
    /// Full markdown documentation, including bad/good examples.
    pub docs: &'static str,
}

/// Which nodes a rule wants to see. `File` rules run once per file with
/// `ctx.node == None`; `Nodes` rules run at every node of the listed kinds
/// in a single tree traversal.
pub enum Pass {
    Nodes(&'static [&'static str]),
    File,
}

/// A rule finding before it is converted to a `Violation`: a byte range
/// into the source plus a message. The engine attaches rule identity and
/// resolves positions.
pub struct RawFinding {
    pub range: Range<usize>,
    pub message: String,
}

impl RawFinding {
    pub fn new(range: Range<usize>, message: impl Into<String>) -> Self {
        Self {
            range,
            message: message.into(),
        }
    }

    pub fn at_node(node: Node<'_>, message: impl Into<String>) -> Self {
        Self::new(node.byte_range(), message)
    }
}

/// Per-rule options as parsed from the `[rules.<id>]` config table.
pub struct RuleOptions<'a>(pub &'a toml::Table);

impl RuleOptions<'_> {
    pub fn int(&self, key: &str, default: i64) -> i64 {
        self.0
            .get(key)
            .and_then(|v| v.as_integer())
            .unwrap_or(default)
    }

    pub fn float(&self, key: &str, default: f64) -> f64 {
        self.0
            .get(key)
            .and_then(|v| v.as_float())
            .unwrap_or(default)
    }

    pub fn string(&self, key: &str, default: &str) -> String {
        self.0
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or(default)
            .to_string()
    }

    /// Reads a list of strings from either a TOML array or a comma-separated
    /// string; falls back to splitting `default` on commas.
    pub fn string_list(&self, key: &str, default: &str) -> Vec<String> {
        match self.0.get(key) {
            Some(toml::Value::Array(items)) => items
                .iter()
                .filter_map(|v| v.as_str())
                .map(str::to_string)
                .collect(),
            Some(toml::Value::String(s)) => s
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect(),
            _ => default
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect(),
        }
    }

    pub fn bool(&self, key: &str, default: bool) -> bool {
        self.0.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
    }
}

/// Everything a rule needs to check one file: the source, the tree, the
/// current node (absent for `File` rules), and its resolved settings.
pub struct RuleContext<'a, 'tree> {
    pub source: &'a SourceFile,
    pub tree: &'tree Tree,
    pub node: Option<Node<'tree>>,
    pub settings: &'a RuleSettings,
}

impl<'a, 'tree> RuleContext<'a, 'tree> {
    pub fn text(&self) -> &'a str {
        &self.source.text
    }

    pub fn options(&self) -> RuleOptions<'a> {
        RuleOptions(&self.settings.options)
    }
}

/// Resolved per-rule configuration: an effective severity (never off) and
/// the rule's options table.
#[derive(Clone, Debug)]
pub struct RuleSettings {
    pub severity: Severity,
    pub options: toml::Table,
}

/// The unit of checking.
pub trait Rule: Send + Sync {
    fn meta(&self) -> &'static RuleMeta;
    fn pass(&self) -> Pass;
    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding>;
}

/// Declares `fn meta(&self) -> &'static RuleMeta` for a rule struct.
#[macro_export]
macro_rules! rule_meta {
    ($id:literal, $category:ident, $severity:ident, $description:literal, $docs:expr $(,)?) => {
        fn meta(&self) -> &'static $crate::rule::RuleMeta {
            static META: $crate::rule::RuleMeta = $crate::rule::RuleMeta {
                id: $id,
                category: $crate::rule::Category::$category,
                default_severity: $crate::rule::Severity::$severity,
                description: $description,
                docs: $docs,
            };
            &META
        }
    };
}

/// Converts raw findings into positioned violations under one rule.
pub(crate) fn convert_findings(
    rule: &dyn Rule,
    source: &SourceFile,
    settings: &RuleSettings,
    findings: Vec<RawFinding>,
) -> Vec<Violation> {
    findings
        .into_iter()
        .map(|f| {
            let (line, col) = source.line_col(f.range.start);
            let (end_line, end_col) = source.line_col(f.range.end);
            Violation {
                rule_id: rule.meta().id,
                category: Some(rule.meta().category),
                severity: settings.severity,
                message: f.message,
                line,
                col,
                end_line,
                end_col,
            }
        })
        .collect()
}
