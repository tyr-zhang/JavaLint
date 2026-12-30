//! Project rules loaded from `config.toml` (`[[rule]]`) and `.javalint/rules/*.toml`
//! (with backwards-compatible support for `.javalint/rules/custom/*.toml`).
//!
//! `kind` selects the analysis tier:
//! - `pattern`: Semgrep-style Java code pattern matching (`$A == $B`, `Thread.sleep($...)`)
//! - `java`: High-level Java declarative rules (`target = "method" | "call" | "field" | ...`)
//! - `regex`: Line regex (default for backwards compatibility)
//! - `ast`: Raw tree-sitter query + predicates
//! - `script`: Sandboxed Lua 5.4 escape hatch
//! - or one of the parameterised built-in templates.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use regex::Regex;
use serde::Deserialize;

use crate::config::{deserialize_opt_java_version, RuleSettings};
use crate::diagnostic::{Diagnostic, Phase, Severity};
use crate::source::{ParsedFile, SourceFile};
use crate::symbols::Symbols;

use super::ast::AstRule;
use super::java_rule::JavaRule;
use super::pattern::PatternRule;
use super::script::{self, ScriptRule};
use super::templates::{self, TEMPLATE_KINDS};
use super::CheckCtx;

pub enum RuleImpl {
    Regex(Regex),
    Ast(AstRule),
    Java(Box<JavaRule>),
    Pattern(PatternRule),
    Script(ScriptRule),
    Template,
}

pub struct CustomRule {
    pub id: String,
    pub severity: Severity,
    pub message: String,
    pub fix: Option<String>,
    pub paths: Option<GlobSet>,
    pub exclude: Option<GlobSet>,
    pub min_java: Option<u8>,
    pub max_java: Option<u8>,
    pub kind: String,
    pub imp: RuleImpl,
    pub params: toml::Value,
}

impl CustomRule {
    pub fn matches_java_version(&self, java_version: Option<u8>) -> bool {
        let Some(v) = java_version else {
            return true;
        };
        if let Some(min) = self.min_java {
            if v < min {
                return false;
            }
        }
        if let Some(max) = self.max_java {
            if v > max {
                return false;
            }
        }
        true
    }

    pub fn matches_path(&self, rel_path: &Path) -> bool {
        if let Some(exclude) = &self.exclude {
            if exclude.is_match(rel_path) {
                return false;
            }
        }
        if let Some(paths) = &self.paths {
            return paths.is_match(rel_path);
        }
        true
    }
}

#[derive(Debug, Deserialize)]
struct CustomFile {
    #[serde(default)]
    rule: Vec<CustomEntry>,
}

#[derive(Debug, Deserialize)]
pub struct CustomEntry {
    pub id: String,
    #[serde(default = "default_severity")]
    pub severity: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    pub message: String,
    pub fix: Option<String>,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_opt_java_version")]
    pub min_java: Option<u8>,
    #[serde(default, deserialize_with = "deserialize_opt_java_version")]
    pub max_java: Option<u8>,
    pub query: Option<String>,
    #[serde(rename = "where", default)]
    pub predicates: HashMap<String, toml::Value>,
    pub capture: Option<String>,
    pub script: Option<String>,
    pub script_path: Option<String>,
    #[serde(flatten)]
    pub params: HashMap<String, toml::Value>,
}

fn default_severity() -> String {
    "warning".into()
}

fn default_kind() -> String {
    "regex".into()
}

/// Load all `.toml` rule files directly in `rules_dir/` as well as any legacy
/// `rules_dir/custom/*.toml` files. `builtin.toml` is ignored as a legacy manifest.
pub fn load_dir(rules_dir: &Path) -> Result<Vec<CustomRule>> {
    if !rules_dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths: Vec<PathBuf> = Vec::new();
    collect_toml_files(rules_dir, &mut paths)?;
    let legacy_custom = rules_dir.join("custom");
    if legacy_custom.is_dir() {
        collect_toml_files(&legacy_custom, &mut paths)?;
    }
    paths.sort();

    let mut rules = Vec::new();
    for path in paths {
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let base_dir = path.parent().unwrap_or(rules_dir);
        parse_rules(&text, &path, base_dir, &mut rules)?;
    }
    Ok(rules)
}

fn collect_toml_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        if path.is_file()
            && path.extension().is_some_and(|ext| ext == "toml")
            && path.file_name().is_none_or(|name| name != "builtin.toml")
        {
            out.push(path);
        }
    }
    Ok(())
}

/// Build custom rules declared inline inside `config.toml` (`[[rule]]`).
pub fn build_entries(
    entries: &[CustomEntry],
    path: &Path,
    base_dir: &Path,
) -> Result<Vec<CustomRule>> {
    let mut rules = Vec::new();
    for entry in entries {
        let rule = build_rule(entry, path, base_dir)?;
        if rules.iter().any(|other: &CustomRule| other.id == rule.id) {
            bail!(
                "in {}: duplicate custom rule id {}",
                path.display(),
                rule.id
            );
        }
        rules.push(rule);
    }
    Ok(rules)
}

/// Shipped default best-practice rule pack (active whenever `lint.default_rules = true`).
pub const DEFAULT_RULES_SOURCE: &str = include_str!("../../templates/default-rules.toml");

pub fn load_embedded() -> Result<Vec<CustomRule>> {
    let mut rules = Vec::new();
    parse_rules(
        DEFAULT_RULES_SOURCE,
        Path::new("builtin:default-rules.toml"),
        Path::new("."),
        &mut rules,
    )?;
    Ok(rules)
}

fn parse_rules(text: &str, path: &Path, dir: &Path, rules: &mut Vec<CustomRule>) -> Result<()> {
    let file: CustomFile =
        toml::from_str(text).with_context(|| format!("parsing {}", path.display()))?;
    for entry in &file.rule {
        let rule = build_rule(entry, path, dir)?;
        if rules.iter().any(|other: &CustomRule| other.id == rule.id) {
            bail!(
                "in {}: duplicate custom rule id {}",
                path.display(),
                rule.id
            );
        }
        rules.push(rule);
    }
    Ok(())
}

fn build_globset(globs: &[String], label: &str, rule_id: &str) -> Result<Option<GlobSet>> {
    if globs.is_empty() {
        return Ok(None);
    }
    let mut builder = GlobSetBuilder::new();
    for raw in globs {
        let glob = Glob::new(raw)
            .with_context(|| format!("rule {rule_id}: invalid glob {raw:?} in `{label}`"))?;
        builder.add(glob);
    }
    Ok(Some(builder.build()?))
}

fn build_rule(entry: &CustomEntry, path: &Path, dir: &Path) -> Result<CustomRule> {
    let context = || format!("in {}", path.display());
    if entry.id.is_empty() {
        bail!("{}: rule id must not be empty", context());
    }
    let severity = Severity::parse(&entry.severity).with_context(context)?;
    let paths = build_globset(&entry.paths, "paths", &entry.id).with_context(context)?;
    let exclude = build_globset(&entry.exclude, "exclude", &entry.id).with_context(context)?;
    if let (Some(min), Some(max)) = (entry.min_java, entry.max_java) {
        if min > max {
            bail!(
                "{}: rule {}: min_java ({min}) cannot exceed max_java ({max})",
                context(),
                entry.id
            );
        }
    }
    let kind = entry.kind.as_str();
    let mut rule = CustomRule {
        id: entry.id.clone(),
        severity,
        message: entry.message.clone(),
        fix: entry.fix.clone(),
        paths,
        exclude,
        min_java: entry.min_java,
        max_java: entry.max_java,
        kind: entry.kind.clone(),
        imp: RuleImpl::Template,
        params: toml::Value::Table(toml::map::Map::new()),
    };

    match kind {
        "regex" => {
            reject_fields(entry, &[], Some(&["pattern"]))?;
            let pattern = entry
                .params
                .get("pattern")
                .and_then(toml::Value::as_str)
                .with_context(|| {
                    format!(
                        "{}: rule {} (kind regex) requires pattern",
                        context(),
                        entry.id
                    )
                })?;
            rule.params = toml::Value::Table(toml::map::Map::new());
            rule.imp = RuleImpl::Regex(
                Regex::new(pattern)
                    .with_context(|| format!("{}: invalid pattern for {}", context(), entry.id))?,
            );
        }
        "pattern" => {
            reject_fields(entry, &["where"], Some(&["pattern", "patterns"]))?;
            let mut raw_patterns = Vec::new();
            if let Some(single) = entry.params.get("pattern") {
                let s = single.as_str().with_context(|| {
                    format!("{}: rule {}: `pattern` must be a string", context(), entry.id)
                })?;
                raw_patterns.push(s.to_string());
            }
            if let Some(multi) = entry.params.get("patterns") {
                let arr = multi.as_array().with_context(|| {
                    format!(
                        "{}: rule {}: `patterns` must be an array of strings",
                        context(),
                        entry.id
                    )
                })?;
                for item in arr {
                    let s = item.as_str().with_context(|| {
                        format!(
                            "{}: rule {}: `patterns` entries must be strings",
                            context(),
                            entry.id
                        )
                    })?;
                    raw_patterns.push(s.to_string());
                }
            }
            rule.imp = RuleImpl::Pattern(
                PatternRule::new(raw_patterns, entry.predicates.clone()).with_context(context)?,
            );
        }
        "java" => {
            reject_fields(entry, &[], None)?;
            let mut map = toml::map::Map::new();
            for (key, value) in &entry.params {
                map.insert(key.clone(), value.clone());
            }
            let params_val = toml::Value::Table(map);
            let java_rule = JavaRule::from_params(&params_val).with_context(context)?;
            rule.imp = RuleImpl::Java(Box::new(java_rule));
        }
        "ast" => {
            reject_fields(entry, &["query", "capture", "where"], Some(&[]))?;
            let query = entry.query.as_deref().with_context(|| {
                format!("{}: rule {} (kind ast) requires query", context(), entry.id)
            })?;
            rule.imp = RuleImpl::Ast(
                AstRule::new(query, entry.capture.clone(), entry.predicates.clone())
                    .with_context(context)?,
            );
        }
        "script" => {
            reject_fields(entry, &["script", "script_path"], Some(&[]))?;
            let (source, label) = match (&entry.script, &entry.script_path) {
                (Some(source), None) => (source.clone(), format!("{}:{}", path.display(), entry.id)),
                (None, Some(relative)) => {
                    let script_path = dir.join(relative);
                    let source = fs::read_to_string(&script_path)
                        .with_context(|| format!("reading script {}", script_path.display()))?;
                    (source, script_path.display().to_string())
                }
                _ => bail!(
                    "{}: rule {} (kind script) needs exactly one of script or script_path",
                    context(),
                    entry.id
                ),
            };
            let script = ScriptRule { source, label };
            script.validate().with_context(context)?;
            rule.imp = RuleImpl::Script(script);
        }
        other if TEMPLATE_KINDS.contains(&other) => {
            reject_fields(entry, &[], None)?;
            let mut map = toml::map::Map::new();
            for (key, value) in &entry.params {
                map.insert(key.clone(), value.clone());
            }
            rule.params = toml::Value::Table(map);
            templates::validate(kind, &rule.params).with_context(context)?;
        }
        other => bail!(
            "{}: unknown rule kind {other:?} (expected pattern, java, regex, ast, script, or a template kind)",
            context()
        ),
    }
    Ok(rule)
}

/// Reject fields that belong to another kind, including flattened params.
fn reject_fields(
    entry: &CustomEntry,
    allowed_fields: &[&str],
    allowed_params: Option<&[&str]>,
) -> Result<()> {
    let fields = [
        ("query", entry.query.is_some()),
        ("where", !entry.predicates.is_empty()),
        ("capture", entry.capture.is_some()),
        ("script", entry.script.is_some()),
        ("script_path", entry.script_path.is_some()),
    ];
    for (name, present) in fields {
        if present && !allowed_fields.contains(&name) {
            bail!(
                "rule {} uses {name:?}, which is not valid for its kind",
                entry.id
            );
        }
    }
    if let Some(allowed) = allowed_params {
        for name in entry.params.keys() {
            if !allowed.contains(&name.as_str()) {
                bail!(
                    "rule {} has unknown parameter {name:?} for kind {}",
                    entry.id,
                    entry.kind
                );
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn check(
    rule: &CustomRule,
    rel_path: &Path,
    source: &SourceFile,
    parsed: &ParsedFile,
    symbols: &Symbols,
    settings: &RuleSettings,
    java_version: Option<u8>,
    out: &mut Vec<Diagnostic>,
) {
    if !rule.matches_path(rel_path) {
        return;
    }
    let ctx = CheckCtx {
        source,
        root: parsed.tree.root_node(),
        settings,
        symbols,
        java_version,
    };
    let fix = rule.fix.as_deref();
    match &rule.imp {
        RuleImpl::Regex(regex) => {
            for (index, line) in source.text.lines().enumerate() {
                if regex.is_match(line) {
                    out.push(
                        Diagnostic::new(
                            Phase::Lint,
                            Some(source.path.clone()),
                            index + 1,
                            1,
                            settings.severity,
                            rule.id.clone(),
                            rule.message.clone(),
                        )
                        .with_fix(rule.fix.clone()),
                    );
                }
            }
        }
        RuleImpl::Pattern(pat) => pat.check(&rule.id, &rule.message, fix, &ctx, symbols, out),
        RuleImpl::Java(java) => java.check(&rule.id, &rule.message, fix, &ctx, symbols, out),
        RuleImpl::Ast(ast) => ast.check(&rule.id, &rule.message, fix, &ctx, symbols, out),
        RuleImpl::Script(script) => script::apply(&rule.id, &rule.message, fix, script, &ctx, out),
        RuleImpl::Template => templates::apply(
            &rule.kind,
            &rule.params,
            &rule.id,
            &rule.message,
            fix,
            &ctx,
            symbols,
            out,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_kind() {
        let dir = std::env::temp_dir().join(format!("javalint-kind-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("bad.toml");
        fs::write(
            &file,
            "[[rule]]\nid = 'bad'\nkind = 'magic'\nmessage = 'x'\n",
        )
        .unwrap();
        assert!(load_dir(&dir).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn builds_regex_rule() {
        let rule = CustomRule {
            id: "no-todo".into(),
            severity: Severity::Warning,
            message: "remove TODO".into(),
            fix: None,
            paths: None,
            exclude: None,
            min_java: None,
            max_java: None,
            kind: "regex".into(),
            imp: RuleImpl::Regex(Regex::new("TODO").unwrap()),
            params: toml::Value::Table(toml::map::Map::new()),
        };
        let source = SourceFile::new(
            "A.java".into(),
            "// TODO one\nint x = 1; // TODO two\n".into(),
        );
        let parsed = crate::source::parse(&source);
        let symbols = Symbols::collect(parsed.tree.root_node(), &source.text);
        let mut out = Vec::new();
        check(
            &rule,
            Path::new("A.java"),
            &source,
            &parsed,
            &symbols,
            &RuleSettings::default(),
            None,
            &mut out,
        );
        assert_eq!(out.len(), 2);
    }
}
