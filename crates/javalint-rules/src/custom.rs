//! Team rules from `.javalint/rules/*.toml` — two entry kinds per file:
//!
//! 1. **Built-in manifest entries** (`id` + optional `severity`, no
//!    `pattern`): enable the named built-in rule and pin its severity.
//!    `--init` materialises the `checkstyle` and `security` presets this
//!    way; the directory is the project's source of truth.
//! 2. **Custom regex rules** (`id` + `pattern` + optional
//!    `severity`/`message`): Rust regexes matched line-by-line.
//!
//! ```toml
//! [[rule]]
//! id = "empty-catch"
//! severity = "error"          # built-in manifest entry
//!
//! [[rule]]
//! id = "no-runtime-exec"
//! severity = "error"
//! pattern = 'Runtime\.getRuntime\(\)\.exec'
//! message = "禁止直接执行外部命令"
//! ```
//!
//! Entries in this directory win over `select`/`ignore` in the main
//! config; `javalint.toml` `[rules.<id>]` still overrides afterwards.
//! Comment out an entry (or set `severity = "off"`) to disable it.

use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use regex::Regex;
use serde::Deserialize;

use javalint_core::{
    Category, ManifestEntry, Pass, RawFinding, Rule, RuleContext, RuleMeta, Severity,
};

/// What loading a rules directory produced.
pub struct LoadedRules {
    /// Regex rules declared with a `pattern`.
    pub rules: Vec<Arc<dyn Rule>>,
    /// Built-in enablement entries (no `pattern`).
    pub manifest: Vec<ManifestEntry>,
}

#[derive(Debug, Default, Deserialize)]
struct RuleSpec {
    id: String,
    #[serde(default)]
    severity: Option<String>,
    #[serde(default)]
    pattern: Option<String>,
    #[serde(default)]
    message: Option<String>,
}

struct RegexRule {
    meta: &'static RuleMeta,
    regex: Regex,
    message: String,
}

impl Rule for RegexRule {
    fn meta(&self) -> &'static RuleMeta {
        self.meta
    }

    fn pass(&self) -> Pass {
        Pass::File
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let source = ctx.source;
        let mut findings = Vec::new();
        for line in 1..=source.line_count() {
            let range = source.line_range(line);
            let line_text = &source.text[range.clone()];
            if let Some(m) = self.regex.find(line_text) {
                findings.push(RawFinding::new(
                    range.start + m.start()..range.start + m.end(),
                    self.message.clone(),
                ));
            }
        }
        findings
    }
}

fn severity_parse(id: &str, raw: &str) -> Result<Option<Severity>> {
    match raw {
        "error" => Ok(Some(Severity::Error)),
        "warning" => Ok(Some(Severity::Warning)),
        // Explicit off = the entry is disabled; the loader drops it.
        "off" => Ok(None),
        other => anyhow::bail!(
            "rule `{id}`: severity must be `error`, `warning`, or `off`, got `{other}`"
        ),
    }
}

fn build_regex_rule(spec: &RuleSpec) -> Result<Arc<dyn Rule>> {
    if spec.id.is_empty() {
        anyhow::bail!("custom rule `id` must not be empty");
    }
    let pattern = spec
        .pattern
        .as_deref()
        .context("custom rule needs a `pattern`")?;
    let regex =
        Regex::new(pattern).with_context(|| format!("rule `{}`: invalid regex", spec.id))?;
    let severity = match spec.severity.as_deref() {
        None => Severity::Warning,
        Some(raw) => severity_parse(&spec.id, raw)?
            .context("severity `off` has no effect on a pattern rule; remove the entry instead")?,
    };
    let message = spec
        .message
        .clone()
        .unwrap_or_else(|| format!("Matched custom rule `{}`.", spec.id));
    // RuleMeta requires 'static; rules live for the whole process, so
    // leaking the (tiny) metadata is intentional.
    let meta: &'static RuleMeta = Box::leak(Box::new(RuleMeta {
        id: leak(&spec.id),
        category: Category::Custom,
        default_severity: severity,
        description: leak(&message),
        docs: "",
    }));
    Ok(Arc::new(RegexRule {
        meta,
        regex,
        message,
    }))
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

/// Loads every `*.toml` (manifest/regex entries) and `*.lua` (scripted
/// rules) under `dir` (created by `--init` as `.javalint/rules/`).
/// Missing directory yields an empty manifest.
pub fn load_rules_dir(dir: &Path) -> Result<LoadedRules> {
    let mut loaded = LoadedRules {
        rules: Vec::new(),
        manifest: Vec::new(),
    };
    if !dir.is_dir() {
        return Ok(loaded);
    }
    let mut entries: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .collect();
    entries.sort();
    entries.retain(|p| p.extension().is_some_and(|e| e == "toml"));
    for path in entries {
        let raw = std::fs::read_to_string(&path)
            .with_context(|| format!("cannot read rule file {}", path.display()))?;
        // Parse as a value first: a fully-commented (empty) document is a
        // valid no-op file, not an error.
        let value: toml::Value = toml::from_str(&raw)
            .with_context(|| format!("invalid rule file {}", path.display()))?;
        let Some(items) = value.get("rule").and_then(|v| v.as_array()) else {
            continue;
        };
        for item in items {
            let table = item
                .as_table()
                .with_context(|| format!("rule entry in {} must be a table", path.display()))?;
            let id = table
                .get("id")
                .and_then(|v| v.as_str())
                .context("rule entry needs an `id`")?
                .to_string();
            let severity = match table.get("severity").and_then(|v| v.as_str()) {
                Some(raw) => severity_parse(&id, raw)?,
                None => None,
            };
            let pattern = table
                .get("pattern")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            match pattern {
                Some(pattern) => {
                    let spec = RuleSpec {
                        id: id.clone(),
                        severity: table
                            .get("severity")
                            .and_then(|v| v.as_str())
                            .map(str::to_string),
                        pattern: Some(pattern),
                        message: table
                            .get("message")
                            .and_then(|v| v.as_str())
                            .map(str::to_string),
                    };
                    loaded.rules.push(build_regex_rule(&spec)?);
                }
                None => {
                    // Built-in manifest entry: severity off => disabled (skip).
                    let Some(sev) = severity else { continue };
                    let mut options = table.clone();
                    for key in ["id", "severity", "pattern", "message"] {
                        options.remove(key);
                    }
                    loaded.manifest.push(ManifestEntry {
                        id,
                        severity: Some(sev),
                        options,
                    });
                }
            }
        }
    }
    loaded.rules.extend(crate::lua_rule::load_lua_rules(dir)?);
    Ok(loaded)
}
