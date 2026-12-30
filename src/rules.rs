//! Rule registry, strategy resolution, and per-file dispatch.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use tree_sitter::Node;

use crate::config::{LintConfig, RuleSettings};
use crate::diagnostic::{Diagnostic, Phase, Severity};
use crate::source::{walk, ParsedFile, SourceFile};
use crate::symbols::Symbols;

pub mod ast;
pub mod builtins;
pub mod custom;
pub mod java_rule;
pub mod pattern;
pub mod script;
pub mod templates;

use custom::CustomRule;

#[derive(Clone, Copy, Debug)]
pub struct RuleMeta {
    pub id: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub default_severity: Severity,
    /// Built-in strategies that enable this rule by default.
    pub presets: &'static [&'static str],
}

pub static BUILTIN_RULES: &[RuleMeta] = &[
    RuleMeta {
        id: "system-out-print",
        category: "convention",
        description: "Use a logger instead of System.out/err.",
        default_severity: Severity::Warning,
        presets: &["minimal", "recommended"],
    },
    RuleMeta {
        id: "transactional-annotation",
        category: "convention",
        description: "Report @Transactional usage for transaction-boundary review.",
        default_severity: Severity::Warning,
        presets: &["minimal", "recommended"],
    },
    RuleMeta {
        id: "boxed-number-equality",
        category: "correctness",
        description: "Boxed numbers must not be compared with == or !=.",
        default_severity: Severity::Error,
        presets: &["minimal", "recommended"],
    },
    RuleMeta {
        id: "empty-catch",
        category: "correctness",
        description: "Catch blocks must not be empty.",
        default_severity: Severity::Error,
        presets: &["recommended"],
    },
    RuleMeta {
        id: "print-stack-trace",
        category: "convention",
        description: "Do not print stack traces directly; use a logger.",
        default_severity: Severity::Warning,
        presets: &["recommended"],
    },
    RuleMeta {
        id: "hardcoded-credential",
        category: "security",
        description: "Do not assign string literals to password/secret/token fields.",
        default_severity: Severity::Error,
        presets: &["recommended"],
    },
    RuleMeta {
        id: "line-too-long",
        category: "style",
        description: "Limit line length (option: max, default 120).",
        default_severity: Severity::Warning,
        presets: &["recommended"],
    },
    RuleMeta {
        id: "switch-without-default",
        category: "correctness",
        description: "Switch blocks should have a default branch.",
        default_severity: Severity::Warning,
        presets: &["recommended"],
    },
    RuleMeta {
        id: "switch-fallthrough",
        category: "correctness",
        description: "Switch cases must not fall through to the next case.",
        default_severity: Severity::Warning,
        presets: &["recommended"],
    },
    RuleMeta {
        id: "mutable-static-field",
        category: "correctness",
        description: "Static collections must be final and immutable or unmodifiable.",
        default_severity: Severity::Warning,
        presets: &["recommended"],
    },
    RuleMeta {
        id: "todo-comment",
        category: "style",
        description: "Report TODO/FIXME comments before release.",
        default_severity: Severity::Warning,
        presets: &["all"],
    },
];

pub enum ActiveRule {
    Builtin {
        meta: &'static RuleMeta,
        settings: RuleSettings,
    },
    Custom {
        rule: Box<CustomRule>,
        settings: RuleSettings,
    },
}

#[derive(Debug, Default, Deserialize)]
struct Manifest {
    #[serde(default)]
    rules: HashMap<String, ManifestEntry>,
}

#[derive(Debug, Deserialize)]
struct ManifestEntry {
    enabled: Option<bool>,
    severity: Option<String>,
    #[serde(default = "empty_options")]
    options: toml::Value,
}

fn empty_options() -> toml::Value {
    toml::Value::Table(toml::map::Map::new())
}

/// Resolve the built-in strategy plus the project-local rules directory into
/// the exact set of rules for this run.
pub fn resolve(lint: &LintConfig, root: &Path, use_embedded: bool) -> Result<Vec<ActiveRule>> {
    // `rules_dir` is relative to the discovered `.javalint/` directory.
    let rules_dir = root.join(crate::config::CONFIG_DIR).join(&lint.rules_dir);
    let manifest_path = rules_dir.join("builtin.toml");
    let manifest: Manifest = if manifest_path.is_file() {
        let text = fs::read_to_string(&manifest_path)
            .with_context(|| format!("reading {}", manifest_path.display()))?;
        toml::from_str(&text).with_context(|| format!("parsing {}", manifest_path.display()))?
    } else {
        Manifest::default()
    };

    let mut custom_rules = custom::load(&rules_dir.join("custom"))?;
    if use_embedded {
        custom_rules.extend(custom::load_embedded()?);
    }
    let mut seen = HashSet::new();
    for rule in &custom_rules {
        if BUILTIN_RULES.iter().any(|meta| meta.id == rule.id) {
            bail!("custom rule id {:?} collides with a built-in rule", rule.id);
        }
        if !seen.insert(rule.id.as_str()) {
            bail!("duplicate custom rule id {:?}", rule.id);
        }
    }
    let known: Vec<&str> = BUILTIN_RULES
        .iter()
        .map(|rule| rule.id)
        .chain(custom_rules.iter().map(|rule| rule.id.as_str()))
        .collect();

    for id in manifest.rules.keys() {
        if !known.contains(&id.as_str()) {
            bail!(
                "in {}: unknown rule {id:?} (see `javalint rules` for valid ids)",
                manifest_path.display()
            );
        }
    }
    for id in lint.enable.iter().chain(lint.disable.iter()) {
        if !known.contains(&id.as_str()) {
            bail!("unknown rule {id:?} in lint.enable/lint.disable");
        }
    }

    let mut active = Vec::new();
    for meta in BUILTIN_RULES {
        let entry = manifest.rules.get(meta.id);
        let settings = settings_for(meta.default_severity, entry);
        if is_enabled(meta.id, entry, lint, false) {
            active.push(ActiveRule::Builtin { meta, settings });
        }
    }
    for rule in custom_rules {
        let entry = manifest.rules.get(rule.id.as_str());
        let settings = settings_for(rule.severity, entry);
        if is_enabled(&rule.id, entry, lint, true) {
            active.push(ActiveRule::Custom {
                rule: Box::new(rule),
                settings,
            });
        }
    }
    Ok(active)
}

fn settings_for(default: Severity, entry: Option<&ManifestEntry>) -> RuleSettings {
    let severity = entry
        .and_then(|entry| entry.severity.as_deref())
        .and_then(|value| Severity::parse(value).ok())
        .unwrap_or(default);
    RuleSettings {
        severity,
        options: entry
            .map(|entry| entry.options.clone())
            .unwrap_or_else(empty_options),
    }
}

fn is_enabled(id: &str, entry: Option<&ManifestEntry>, lint: &LintConfig, custom: bool) -> bool {
    if lint.disable.iter().any(|disabled| disabled == id) {
        return false;
    }
    if let Some(severity) = entry.and_then(|entry| entry.severity.as_deref()) {
        if severity == "off" {
            return false;
        }
    }
    if entry.is_some_and(|entry| entry.enabled == Some(false)) {
        return false;
    }
    let preset_member = BUILTIN_RULES
        .iter()
        .find(|rule| rule.id == id)
        .is_some_and(|rule| lint.preset == "all" || rule.presets.contains(&lint.preset.as_str()));
    preset_member
        || custom
        || entry.is_some_and(|entry| entry.enabled == Some(true))
        || lint.enable.iter().any(|enabled| enabled == id)
}

pub struct CheckCtx<'a> {
    pub source: &'a SourceFile,
    pub root: Node<'a>,
    pub settings: &'a RuleSettings,
    pub symbols: &'a Symbols,
}

impl CheckCtx<'_> {
    pub fn report(
        &self,
        rule_id: &str,
        node: Node<'_>,
        message: impl Into<String>,
        hint: Option<String>,
        out: &mut Vec<Diagnostic>,
    ) {
        self.report_with_fix(rule_id, node, message, None, hint, out);
    }

    pub fn report_with_fix(
        &self,
        rule_id: &str,
        node: Node<'_>,
        message: impl Into<String>,
        fix: Option<String>,
        hint: Option<String>,
        out: &mut Vec<Diagnostic>,
    ) {
        let (line, column) = self.source.line_col(node.start_byte());
        self.report_at_with_fix(rule_id, line, column, message, fix, hint, out);
    }

    pub fn report_at(
        &self,
        rule_id: &str,
        line: usize,
        column: usize,
        message: impl Into<String>,
        hint: Option<String>,
        out: &mut Vec<Diagnostic>,
    ) {
        self.report_at_with_fix(rule_id, line, column, message, None, hint, out);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn report_at_with_fix(
        &self,
        rule_id: &str,
        line: usize,
        column: usize,
        message: impl Into<String>,
        fix: Option<String>,
        hint: Option<String>,
        out: &mut Vec<Diagnostic>,
    ) {
        let mut diagnostic = Diagnostic::new(
            Phase::Lint,
            Some(self.source.path.clone()),
            line,
            column,
            self.settings.severity,
            rule_id,
            message,
        )
        .with_fix(fix);
        diagnostic.hint = hint;
        out.push(diagnostic);
    }
}

pub fn check_file(
    active: &[ActiveRule],
    rel_path: &Path,
    source: &SourceFile,
    parsed: &ParsedFile,
    symbols: &Symbols,
    out: &mut Vec<Diagnostic>,
) {
    let root = parsed.tree.root_node();
    for rule in active {
        match rule {
            ActiveRule::Builtin { meta, settings } => {
                let ctx = CheckCtx {
                    source,
                    root,
                    settings,
                    symbols,
                };
                builtins::apply(meta.id, &ctx, out);
            }
            ActiveRule::Custom { rule, settings } => {
                custom::check(rule, rel_path, source, parsed, symbols, settings, out);
            }
        }
    }
}

/// Convenience used by tests and docs to list the built-in strategy names.
pub fn presets() -> &'static [&'static str] {
    &["minimal", "recommended", "all"]
}

/// Visit every node of a given kind in pre-order.
pub fn each_node<'tree>(root: Node<'tree>, kind: &str, visit: &mut impl FnMut(Node<'tree>)) {
    walk(root, &mut |node| {
        if node.kind() == kind {
            visit(node);
        }
    });
}
