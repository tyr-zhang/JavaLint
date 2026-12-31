//! Rule registry, strategy resolution, and per-file dispatch.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use tree_sitter::Node;

use crate::config::{empty_options, LoadedConfig, RuleOverride, RuleSettings};
use crate::diagnostic::{Diagnostic, Phase, Severity};
use crate::source::{walk, ParsedFile, SourceFile};
use crate::symbols::Symbols;

pub mod ast;
pub mod builtins;
pub mod custom;
mod definite;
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
}

pub static BUILTIN_RULES: &[RuleMeta] = &[
    // --- Runtime correctness & compatibility rules ---
    RuleMeta {
        id: "string-equality",
        category: "correctness",
        description: "Strings must not be compared with == or != (use equals()).",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "boxed-number-equality",
        category: "correctness",
        description: "Boxed numbers must not be compared with == or !=.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "self-comparison",
        category: "correctness",
        description: "Comparing or assigning an expression to itself is always a bug.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "bigdecimal-double-constructor",
        category: "correctness",
        description: "new BigDecimal(double) loses binary floating-point precision.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "bigdecimal-equals",
        category: "correctness",
        description: "BigDecimal.equals() compares scale (1.0 != 1.00); use compareTo() == 0.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "bigdecimal-ignored-result",
        category: "correctness",
        description: "BigDecimal is immutable; discarding the result of an operation leaves the original value unchanged.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "bigdecimal-divide-without-rounding",
        category: "correctness",
        description: "Exact BigDecimal division of constants with a non-terminating quotient throws ArithmeticException without rounding.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "division-by-zero",
        category: "correctness",
        description: "Integer division or BigDecimal.divide() with a statically proven zero divisor throws ArithmeticException.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "integer-overflow",
        category: "correctness",
        description: "Statically proven int/long arithmetic overflow silently wraps around.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "empty-catch",
        category: "correctness",
        description: "Empty catch blocks silently swallow runtime exceptions.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "return-in-finally",
        category: "correctness",
        description: "return/throw inside finally silently discards exceptions from try/catch.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "exception-lost",
        category: "correctness",
        description: "Throwing a new exception inside catch without passing the caught exception loses the original cause.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "switch-fallthrough",
        category: "correctness",
        description: "Switch cases must not accidentally fall through to the next case.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "collection-remove-in-foreach",
        category: "correctness",
        description: "Mutating a collection inside its own for-each loop throws ConcurrentModificationException.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "equals-without-hashcode",
        category: "correctness",
        description: "Overriding equals() without hashCode() (or vice versa) breaks HashMap/HashSet.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "inverted-null-check",
        category: "correctness",
        description: "Inverted null guard (x == null && x.foo() or x != null || x.foo()) throws NullPointerException.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "nullable-unboxing",
        category: "correctness",
        description: "Unboxing a wrapper proven null or @Nullable throws NullPointerException.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "private-spring-aop",
        category: "correctness",
        description: "@Transactional/@Async/@Cacheable on private/static/final methods is ignored by Spring AOP.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "mutable-static-field",
        category: "correctness",
        description: "Non-final static collections shared across threads cause race conditions and data corruption.",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "java-version-feature",
        category: "compatibility",
        description: "Java syntax or APIs newer than the target java_version fail to compile/run.",
        default_severity: Severity::Error,
    },
    // --- Style / convention / security rules ---
    RuleMeta {
        id: "hardcoded-credential",
        category: "security",
        description: "Do not assign string literals to password/secret/token fields.",
        default_severity: Severity::Error,
    },
    RuleMeta {
        id: "switch-without-default",
        category: "convention",
        description: "Switch blocks should have a default branch.",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "system-out-print",
        category: "convention",
        description: "Use a logger instead of System.out/err.",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "transactional-annotation",
        category: "convention",
        description: "Report @Transactional usage for transaction-boundary review.",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "print-stack-trace",
        category: "convention",
        description: "Do not print stack traces directly; use a logger.",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "line-too-long",
        category: "style",
        description: "Limit line length (option: max, default 120).",
        default_severity: Severity::Warning,
    },
    RuleMeta {
        id: "todo-comment",
        category: "style",
        description: "Report TODO/FIXME comments before release.",
        default_severity: Severity::Warning,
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

/// Resolve all built-in rules (enabled by default) together with overrides and
/// custom rules declared in `[lint] rule_files` and inline in the config file.
pub fn resolve(loaded: &LoadedConfig, java_version: Option<u8>) -> Result<Vec<ActiveRule>> {
    let cfg_path = loaded
        .path
        .as_deref()
        .unwrap_or_else(|| Path::new("javalint.toml"));

    // 1. Load declared rule files in listed order. Missing files are skipped so
    //    zero-config projects work without scaffolding. Later files win on id.
    let mut overrides: HashMap<String, (RuleOverride, PathBuf)> = HashMap::new();
    let mut all_custom: Vec<CustomRule> = Vec::new();
    for path in loaded.resolved_rule_files() {
        if !path.exists() {
            continue;
        }
        if !path.is_file() {
            bail!("rule file is not a file: {}", path.display());
        }
        let (file_overrides, file_rules) = custom::load_file(&path)?;
        for (id, entry) in file_overrides {
            overrides.insert(id, (entry, path.clone()));
        }
        all_custom.extend(file_rules);
    }

    // 2. Inline config entries take precedence over declared rule files.
    for (id, entry) in &loaded.config.rules {
        overrides.insert(id.clone(), (entry.clone(), cfg_path.to_path_buf()));
    }
    all_custom.extend(custom::build_entries(
        &loaded.config.custom_rules,
        cfg_path,
        &loaded.config_dir,
    )?);

    // 3. Validate custom rule ids and `[rules.*]` overrides.
    let mut seen_user = HashSet::new();
    for rule in &all_custom {
        if BUILTIN_RULES.iter().any(|meta| meta.id == rule.id) {
            bail!("custom rule id {:?} collides with a built-in rule", rule.id);
        }
        if !seen_user.insert(rule.id.as_str()) {
            bail!("duplicate custom rule id {:?}", rule.id);
        }
    }
    let known: HashSet<&str> = BUILTIN_RULES
        .iter()
        .map(|rule| rule.id)
        .chain(all_custom.iter().map(|rule| rule.id.as_str()))
        .collect();
    for (id, (entry, source)) in &overrides {
        if !known.contains(id.as_str()) {
            bail!(
                "unknown rule {id:?} in [rules] of {} (see `javalint rules` for valid ids)",
                source.display()
            );
        }
        entry
            .validate()
            .with_context(|| format!("in {}: [rules.{id:?}]", source.display()))?;
    }

    // 4. Activate: all rules are on unless explicitly disabled via
    //    `enabled = false` or `severity = "off"`.
    let mut active = Vec::new();
    for meta in BUILTIN_RULES {
        let entry = overrides.get(meta.id).map(|(entry, _)| entry);
        if is_enabled(entry) {
            active.push(ActiveRule::Builtin {
                meta,
                settings: settings_for(meta.default_severity, entry),
            });
        }
    }
    for rule in all_custom {
        if !rule.matches_java_version(java_version) {
            continue;
        }
        let entry = overrides.get(rule.id.as_str()).map(|(entry, _)| entry);
        if is_enabled(entry) {
            let settings = settings_for(rule.severity, entry);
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
        .filter(|value| *value != "off")
        .and_then(|value| Severity::parse(value).ok())
        .unwrap_or(default);
    RuleSettings {
        severity,
        options: entry
            .map(|entry| entry.options.clone())
            .unwrap_or_else(empty_options),
    }
}

fn is_enabled(entry: Option<&RuleOverride>) -> bool {
    let Some(entry) = entry else {
        return true;
    };
    if entry.severity.as_deref() == Some("off") {
        return false;
    }
    entry.enabled != Some(false)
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

/// Visit every node of a given kind in pre-order.
pub fn each_node<'tree>(root: Node<'tree>, kind: &str, visit: &mut impl FnMut(Node<'tree>)) {
    walk(root, &mut |node| {
        if node.kind() == kind {
            visit(node);
        }
    });
}
