//! Project rules in `.javalint/rules/custom/*.toml`.
//!
//! `kind` selects the analysis tier: `regex` (line pattern), `ast`
//! (tree-sitter query + predicates), `script` (sandboxed Lua), or one of the
//! parameterised built-in templates.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{bail, Context, Result};
use regex::Regex;
use serde::Deserialize;

use crate::config::RuleSettings;
use crate::diagnostic::{Diagnostic, Phase, Severity};
use crate::source::{ParsedFile, SourceFile};
use crate::symbols::Symbols;

use super::ast::AstRule;
use super::script::{self, ScriptRule};
use super::templates::{self, TEMPLATE_KINDS};
use super::CheckCtx;

pub enum RuleImpl {
    Regex(Regex),
    Ast(AstRule),
    Script(ScriptRule),
    Template,
}

pub struct CustomRule {
    pub id: String,
    pub severity: Severity,
    pub message: String,
    pub kind: String,
    pub imp: RuleImpl,
    pub params: toml::Value,
}

#[derive(Debug, Deserialize)]
struct CustomFile {
    #[serde(default)]
    rule: Vec<CustomEntry>,
}

#[derive(Debug, Deserialize)]
struct CustomEntry {
    id: String,
    #[serde(default = "default_severity")]
    severity: String,
    #[serde(default = "default_kind")]
    kind: String,
    message: String,
    query: Option<String>,
    #[serde(rename = "where", default)]
    predicates: HashMap<String, toml::Value>,
    capture: Option<String>,
    script: Option<String>,
    script_path: Option<String>,
    #[serde(flatten)]
    params: HashMap<String, toml::Value>,
}

fn default_severity() -> String {
    "warning".into()
}

fn default_kind() -> String {
    "regex".into()
}

pub fn load(dir: &Path) -> Result<Vec<CustomRule>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths: Vec<_> = fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "toml")
        })
        .collect();
    paths.sort();

    let mut rules = Vec::new();
    for path in paths {
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        parse_rules(&text, &path, dir, &mut rules)?;
    }
    Ok(rules)
}

/// The shipped best-practice pack is used only when a project has no
/// `.javalint/config.toml`; `--init` materialises the same file locally.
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
    for entry in file.rule {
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

fn build_rule(entry: CustomEntry, path: &Path, dir: &Path) -> Result<CustomRule> {
    let context = || format!("in {}", path.display());
    if entry.id.is_empty() {
        bail!("{}: rule id must not be empty", context());
    }
    let severity = Severity::parse(&entry.severity).with_context(context)?;
    let kind = entry.kind.as_str();
    let mut rule = CustomRule {
        id: entry.id.clone(),
        severity,
        message: entry.message.clone(),
        kind: entry.kind.clone(),
        imp: RuleImpl::Template,
        params: toml::Value::Table(toml::map::Map::new()),
    };

    match kind {
        "regex" => {
            reject_fields(&entry, &[], Some(&["pattern"]))?;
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
        "ast" => {
            reject_fields(&entry, &["query", "capture", "where"], Some(&[]))?;
            let query = entry.query.with_context(|| {
                format!("{}: rule {} (kind ast) requires query", context(), entry.id)
            })?;
            rule.imp = RuleImpl::Ast(
                AstRule::new(&query, entry.capture, entry.predicates).with_context(context)?,
            );
        }
        "script" => {
            reject_fields(&entry, &["script", "script_path"], Some(&[]))?;
            let (source, label) = match (entry.script, entry.script_path) {
                (Some(source), None) => (source, format!("{}:{}", path.display(), entry.id)),
                (None, Some(relative)) => {
                    let script_path = dir.join(&relative);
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
            reject_fields(&entry, &[], None)?;
            let mut map = toml::map::Map::new();
            for (key, value) in entry.params {
                map.insert(key, value);
            }
            rule.params = toml::Value::Table(map);
            templates::validate(kind, &rule.params).with_context(context)?;
        }
        other => bail!(
            "{}: unknown rule kind {other:?} (expected regex, ast, script, or a template kind)",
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

pub fn check(
    rule: &CustomRule,
    source: &SourceFile,
    parsed: &ParsedFile,
    symbols: &Symbols,
    settings: &RuleSettings,
    out: &mut Vec<Diagnostic>,
) {
    let ctx = CheckCtx {
        source,
        root: parsed.tree.root_node(),
        settings,
        symbols,
    };
    match &rule.imp {
        RuleImpl::Regex(regex) => {
            for (index, line) in source.text.lines().enumerate() {
                if regex.is_match(line) {
                    out.push(Diagnostic::new(
                        Phase::Lint,
                        Some(source.path.clone()),
                        index + 1,
                        1,
                        settings.severity,
                        rule.id.clone(),
                        rule.message.clone(),
                    ));
                }
            }
        }
        RuleImpl::Ast(ast) => ast.check(&rule.id, &rule.message, &ctx, symbols, out),
        RuleImpl::Script(script) => script::apply(&rule.id, &rule.message, script, &ctx, out),
        RuleImpl::Template => templates::apply(
            &rule.kind,
            &rule.params,
            &rule.id,
            &rule.message,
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
        assert!(load(&dir).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn builds_regex_rule() {
        let rule = CustomRule {
            id: "no-todo".into(),
            severity: Severity::Warning,
            message: "remove TODO".into(),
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
            &source,
            &parsed,
            &symbols,
            &RuleSettings::default(),
            &mut out,
        );
        assert_eq!(out.len(), 2);
    }
}
