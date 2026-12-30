//! Rule registry, strategy resolution, and per-file dispatch.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use tree_sitter::Node;

use crate::config::{empty_options, LintConfig, LoadedConfig, RuleOverride, RuleSettings};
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
    // --- Runtime correctness rules (active in `recommended`; core subset in `minimal`) ---
    RuleMeta {
        id: "string-equality",
        category: "correctness",
        description: "Strings must not be compared with == or != (use equals()).",
        default_severity: Severity::Error,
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
        id: "self-comparison",
        category: "correctness",
        description: "Comparing or assigning an expression to itself is always a bug.",
        default_severity: Severity::Error,
        presets: &["minimal", "recommended"],
    },
    RuleMeta {
        id: "bigdecimal-double-constructor",
        category: "correctness",
        description: "new BigDecimal(double) loses binary floating-point precision.",
        default_severity: Severity::Error,
        presets: &["minimal", "recommended"],
    },
    RuleMeta {
        id: "bigdecimal-equals",
        category: "correctness",
        description: "BigDecimal.equals() compares scale (1.0 != 1.00); use compareTo() == 0.",
        default_severity: Severity::Error,
        presets: &["recommended"],
    },
    RuleMeta {
        id: "empty-catch",
        category: "correctness",
        description: "Empty catch blocks silently swallow runtime exceptions.",
        default_severity: Severity::Error,
        presets: &["minimal", "recommended"],
    },
    RuleMeta {
        id: "return-in-finally",
        category: "correctness",
        description: "return/throw inside finally silently discards exceptions from try/catch.",
        default_severity: Severity::Error,
        presets: &["minimal", "recommended"],
    },
    RuleMeta {
        id: "switch-fallthrough",
        category: "correctness",
        description: "Switch cases must not accidentally fall through to the next case.",
        default_severity: Severity::Error,
        presets: &["recommended"],
    },
    RuleMeta {
        id: "collection-remove-in-foreach",
        category: "correctness",
        description: "Mutating a collection inside its own for-each loop throws ConcurrentModificationException.",
        default_severity: Severity::Error,
        presets: &["minimal", "recommended"],
    },
    RuleMeta {
        id: "equals-without-hashcode",
        category: "correctness",
        description: "Overriding equals() without hashCode() (or vice versa) breaks HashMap/HashSet.",
        default_severity: Severity::Error,
        presets: &["recommended"],
    },
    RuleMeta {
        id: "inverted-null-check",
        category: "correctness",
        description: "Inverted null guard (x == null && x.foo() or x != null || x.foo()) throws NullPointerException.",
        default_severity: Severity::Error,
        presets: &["minimal", "recommended"],
    },
    RuleMeta {
        id: "private-spring-aop",
        category: "correctness",
        description: "@Transactional/@Async/@Cacheable on private/static/final methods is ignored by Spring AOP.",
        default_severity: Severity::Error,
        presets: &["minimal", "recommended"],
    },
    RuleMeta {
        id: "mutable-static-field",
        category: "correctness",
        description: "Non-final static collections shared across threads cause race conditions and data corruption.",
        default_severity: Severity::Warning,
        presets: &["recommended"],
    },
    RuleMeta {
        id: "java-version-feature",
        category: "compatibility",
        description: "Java syntax or APIs newer than the target java_version fail to compile/run.",
        default_severity: Severity::Error,
        presets: &["minimal", "recommended"],
    },
    // --- Optional style / convention / security rules (opt-in via `preset = "all"` or `lint.enable`) ---
    RuleMeta {
        id: "hardcoded-credential",
        category: "security",
        description: "Do not assign string literals to password/secret/token fields.",
        default_severity: Severity::Error,
        presets: &["all"],
    },
    RuleMeta {
        id: "switch-without-default",
        category: "convention",
        description: "Switch blocks should have a default branch.",
        default_severity: Severity::Warning,
        presets: &["all"],
    },
    RuleMeta {
        id: "system-out-print",
        category: "convention",
        description: "Use a logger instead of System.out/err.",
        default_severity: Severity::Warning,
        presets: &["all"],
    },
    RuleMeta {
        id: "transactional-annotation",
        category: "convention",
        description: "Report @Transactional usage for transaction-boundary review.",
        default_severity: Severity::Warning,
        presets: &["all"],
    },
    RuleMeta {
        id: "print-stack-trace",
        category: "convention",
        description: "Do not print stack traces directly; use a logger.",
        default_severity: Severity::Warning,
        presets: &["all"],
    },
    RuleMeta {
        id: "line-too-long",
        category: "style",
        description: "Limit line length (option: max, default 120).",
        default_severity: Severity::Warning,
        presets: &["all"],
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
struct LegacyManifest {
    #[serde(default)]
    rules: HashMap<String, RuleOverride>,
}

/// Resolve default rules (built-ins + optional default best-practice pack)
/// together with custom rules from `javalint.toml` and optional `rules_dir`.
pub fn resolve(loaded: &LoadedConfig, java_version: Option<u8>) -> Result<Vec<ActiveRule>> {
    let lint = &loaded.config.lint;
    let rules_dir = loaded.resolved_rules_dir();

    // 1. Merge per-rule overrides: legacy `rules/builtin.toml` (if present) + `[rules.*]`.
    let mut overrides: HashMap<String, &RuleOverride> = HashMap::new();
    let legacy_manifest: LegacyManifest = match rules_dir.as_deref() {
        Some(dir) => {
            let legacy_manifest_path = dir.join("builtin.toml");
            if legacy_manifest_path.is_file() {
                let text = fs::read_to_string(&legacy_manifest_path)
                    .with_context(|| format!("reading {}", legacy_manifest_path.display()))?;
                toml::from_str(&text)
                    .with_context(|| format!("parsing {}", legacy_manifest_path.display()))?
            } else {
                LegacyManifest::default()
            }
        }
        None => LegacyManifest::default(),
    };
    for (id, entry) in &legacy_manifest.rules {
        overrides.insert(id.clone(), entry);
    }
    for (id, entry) in &loaded.config.rules {
        overrides.insert(id.clone(), entry);
    }

    // 2. Collect user-defined custom rules: inline `[[rule]]` + optional `rules_dir/*.toml`.
    let mut user_rules = Vec::new();
    if !loaded.config.custom_rules.is_empty() {
        let cfg_path = loaded
            .path
            .as_deref()
            .unwrap_or_else(|| Path::new("javalint.toml"));
        user_rules.extend(custom::build_entries(
            &loaded.config.custom_rules,
            cfg_path,
            &loaded.config_dir,
        )?);
    }
    if let Some(dir) = rules_dir.as_deref() {
        user_rules.extend(custom::load_dir(dir)?);
    }

    let mut seen_user = HashSet::new();
    for rule in &user_rules {
        if BUILTIN_RULES.iter().any(|meta| meta.id == rule.id) {
            bail!("custom rule id {:?} collides with a built-in rule", rule.id);
        }
        if !seen_user.insert(rule.id.as_str()) {
            bail!("duplicate custom rule id {:?}", rule.id);
        }
    }

    // 3. Append default best-practice pack when `lint.default_rules = true`
    //    (skipping any id already customised by the user).
    let mut all_custom = user_rules;
    if lint.default_rules {
        for rule in custom::load_embedded()? {
            if !all_custom.iter().any(|existing| existing.id == rule.id) {
                all_custom.push(rule);
            }
        }
    }

    let known: Vec<&str> = BUILTIN_RULES
        .iter()
        .map(|rule| rule.id)
        .chain(all_custom.iter().map(|rule| rule.id.as_str()))
        .collect();

    for id in overrides.keys() {
        if !known.contains(&id.as_str()) {
            bail!("unknown rule {id:?} in [rules] (see `javalint rules` for valid ids)");
        }
    }
    for id in lint.enable.iter().chain(lint.disable.iter()) {
        if !known.contains(&id.as_str()) {
            bail!("unknown rule {id:?} in lint.enable/lint.disable");
        }
    }

    let mut active = Vec::new();
    for meta in BUILTIN_RULES {
        let entry = overrides.get(meta.id).copied();
        let settings = settings_for(meta.default_severity, entry);
        if is_enabled(meta.id, entry, lint, false) {
            active.push(ActiveRule::Builtin { meta, settings });
        }
    }
    for rule in all_custom {
        if !rule.matches_java_version(java_version) {
            continue;
        }
        let entry = overrides.get(rule.id.as_str()).copied();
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

fn settings_for(default: Severity, entry: Option<&RuleOverride>) -> RuleSettings {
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

fn is_enabled(id: &str, entry: Option<&RuleOverride>, lint: &LintConfig, custom: bool) -> bool {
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
    pub java_version: Option<u8>,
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
    java_version: Option<u8>,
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
                    java_version,
                };
                builtins::apply(meta.id, &ctx, out);
            }
            ActiveRule::Custom { rule, settings } => {
                custom::check(
                    rule,
                    rel_path,
                    source,
                    parsed,
                    symbols,
                    settings,
                    java_version,
                    out,
                );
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
