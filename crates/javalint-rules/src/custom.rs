//! Custom rules from `.javalint/rules/*.toml`.
//!
//! Each file may declare any number of rules:
//!
//! ```toml
//! [[rule]]
//! id = "no-runtime-exec"
//! severity = "error"            # error | warning (default: warning)
//! pattern = "Runtime\\.getRuntime\\(\\)\\.exec"
//! message = "禁止直接执行外部命令"   # optional; default mentions the id
//! ```
//!
//! Patterns are Rust regexes matched line-by-line against Java sources.
//! Custom rules are always enabled once the directory exists (the
//! `.javalint` config is the source of truth); disable one with
//! `ignore = ["<id>"]` or `[rules.<id>] severity = "off"`.

use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use regex::Regex;
use serde::Deserialize;

use javalint_core::{Category, Pass, RawFinding, Rule, RuleContext, RuleMeta, Severity};

#[derive(Debug, Deserialize)]
struct CustomRuleSpec {
    id: String,
    #[serde(default = "default_severity")]
    severity: String,
    pattern: String,
    #[serde(default)]
    message: Option<String>,
}

fn default_severity() -> String {
    "warning".to_string()
}

struct CustomRule {
    meta: &'static RuleMeta,
    regex: Regex,
    message: String,
}

impl Rule for CustomRule {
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

impl CustomRuleSpec {
    fn build(&self) -> Result<CustomRule> {
        if self.id.is_empty() {
            anyhow::bail!("custom rule `id` must not be empty");
        }
        let regex = Regex::new(&self.pattern)
            .with_context(|| format!("custom rule `{}`: invalid regex", self.id))?;
        let severity = match self.severity.as_str() {
            "error" => Severity::Error,
            "warning" => Severity::Warning,
            other => anyhow::bail!(
                "custom rule `{}`: severity must be `error` or `warning`, got `{other}`",
                self.id
            ),
        };
        let message = self
            .message
            .clone()
            .unwrap_or_else(|| format!("Matched custom rule `{}`.", self.id));
        // RuleMeta requires 'static; custom rules live for the whole
        // process, so leaking the (tiny) metadata is intentional.
        let meta: &'static RuleMeta = Box::leak(Box::new(RuleMeta {
            id: leak(&self.id),
            category: Category::Custom,
            default_severity: severity,
            description: leak(&message),
            docs: "",
        }));
        Ok(CustomRule {
            meta,
            regex,
            message,
        })
    }
}

/// Intentional leak: `RuleMeta` requires `&'static str`, and custom rules
/// live for the whole process anyway.
fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

/// Loads every `*.toml` under `dir` (created by `--init` as
/// `.javalint/rules/`). Missing directory yields no rules.
pub fn load_custom_rules(dir: &Path) -> Result<Vec<Arc<dyn Rule>>> {
    let mut out: Vec<Arc<dyn Rule>> = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    let mut entries: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .collect();
    entries.sort();
    for path in entries {
        let raw = std::fs::read_to_string(&path)
            .with_context(|| format!("cannot read custom rule file {}", path.display()))?;
        // Parse as a value first: a fully-commented (empty) document is a
        // valid no-op file, not an error.
        let value: toml::Value = toml::from_str(&raw)
            .with_context(|| format!("invalid custom rule file {}", path.display()))?;
        let Some(items) = value.get("rule").and_then(|v| v.as_array()) else {
            continue;
        };
        for item in items {
            let spec: CustomRuleSpec = item
                .clone()
                .try_into()
                .with_context(|| format!("invalid rule entry in {}", path.display()))?;
            out.push(Arc::new(spec.build()?));
        }
    }
    Ok(out)
}
