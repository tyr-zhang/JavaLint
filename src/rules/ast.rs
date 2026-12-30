//! `kind = "ast"` rules: tree-sitter queries with semantic predicates.
//!
//! Captures are exposed to `where` as:
//! - `<capture>_type` / `<capture>_not_type` (lexically scoped declared/inferred type)
//! - `<capture>_text` / `<capture>_not_text`
//! - `<capture>_matches` / `<capture>_not_matches` (regex)
//!
//! A capture named `hit` (or the first capture) is the report location by default.

use std::collections::HashMap;

use anyhow::{anyhow, bail, Context, Result};
use regex::Regex;
use tree_sitter::{Node, Query, QueryCursor};

use crate::diagnostic::Diagnostic;
use crate::symbols::Symbols;

use super::CheckCtx;

#[derive(Debug)]
enum Predicate {
    Types(Vec<String>),
    NotTypes(Vec<String>),
    Text(String),
    NotText(String),
    Matches(Regex),
    NotMatches(Regex),
}

#[derive(Debug)]
pub struct AstRule {
    query: Query,
    capture: String,
    predicates: Vec<(String, Predicate)>,
}

impl AstRule {
    pub fn new(
        source: &str,
        capture: Option<String>,
        where_clause: HashMap<String, toml::Value>,
    ) -> Result<Self> {
        let language = tree_sitter_java::LANGUAGE.into();
        let query = Query::new(&language, source)
            .map_err(|error| anyhow!("invalid tree-sitter query for AST rule: {error}"))?;
        let names: Vec<String> = query
            .capture_names()
            .iter()
            .map(|name| (*name).to_string())
            .collect();
        let predicates = parse_predicates(where_clause, &names)?;
        if let Some(capture) = &capture {
            if !names.contains(capture) {
                bail!("query has no capture named @{capture}");
            }
        }
        Ok(Self {
            query,
            capture: capture.unwrap_or_else(|| "hit".to_string()),
            predicates,
        })
    }

    pub fn check(
        &self,
        rule_id: &str,
        message: &str,
        fix: Option<&str>,
        ctx: &CheckCtx<'_>,
        symbols: &Symbols,
        out: &mut Vec<Diagnostic>,
    ) {
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&self.query, ctx.root, ctx.source.text.as_bytes());
        for found in matches {
            let mut captures: HashMap<String, Node<'_>> = HashMap::new();
            for capture in found.captures {
                let name = self.query.capture_names()[capture.index as usize].to_string();
                captures.entry(name).or_insert(capture.node);
            }
            if !self
                .predicates
                .iter()
                .all(|(name, predicate)| evaluate(predicate, name, &captures, ctx, symbols))
            {
                continue;
            }
            let node = captures
                .get(&self.capture)
                .copied()
                .or_else(|| found.captures.first().map(|capture| capture.node));
            if let Some(node) = node {
                ctx.report_with_fix(rule_id, node, message, fix.map(str::to_string), None, out);
            }
        }
    }
}

fn parse_predicates(
    clause: HashMap<String, toml::Value>,
    captures: &[String],
) -> Result<Vec<(String, Predicate)>> {
    let mut out = Vec::new();
    for (key, value) in clause {
        let (capture, predicate) = if let Some(name) = key.strip_suffix("_not_type") {
            (name, Predicate::NotTypes(strings(&value, &key)?))
        } else if let Some(name) = key.strip_suffix("_type") {
            (name, Predicate::Types(strings(&value, &key)?))
        } else if let Some(name) = key.strip_suffix("_not_text") {
            (
                name,
                Predicate::NotText(
                    value
                        .as_str()
                        .with_context(|| format!("where.{key} must be a string"))?
                        .to_string(),
                ),
            )
        } else if let Some(name) = key.strip_suffix("_text") {
            (
                name,
                Predicate::Text(
                    value
                        .as_str()
                        .with_context(|| format!("where.{key} must be a string"))?
                        .to_string(),
                ),
            )
        } else if let Some(name) = key.strip_suffix("_not_matches") {
            let pat = value
                .as_str()
                .with_context(|| format!("where.{key} must be a regex string"))?;
            (
                name,
                Predicate::NotMatches(
                    Regex::new(pat).with_context(|| format!("invalid regex in where.{key}"))?,
                ),
            )
        } else if let Some(name) = key.strip_suffix("_matches") {
            let pat = value
                .as_str()
                .with_context(|| format!("where.{key} must be a regex string"))?;
            (
                name,
                Predicate::Matches(
                    Regex::new(pat).with_context(|| format!("invalid regex in where.{key}"))?,
                ),
            )
        } else {
            bail!(
                "unknown predicate {key:?} (use <capture>_type, _not_type, _text, _not_text, _matches, or _not_matches)"
            );
        };
        if !captures.iter().any(|name| name == capture) {
            bail!("where.{key} refers to unknown capture @{capture}");
        }
        out.push((capture.to_string(), predicate));
    }
    Ok(out)
}

fn strings(value: &toml::Value, key: &str) -> Result<Vec<String>> {
    if let Some(single) = value.as_str() {
        return Ok(vec![single.to_string()]);
    }
    let values = value
        .as_array()
        .with_context(|| format!("where.{key} must be a string or array of strings"))?;
    values
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .with_context(|| format!("where.{key} must contain only strings"))
        })
        .collect()
}

fn evaluate(
    predicate: &Predicate,
    capture: &str,
    captures: &HashMap<String, Node<'_>>,
    ctx: &CheckCtx<'_>,
    symbols: &Symbols,
) -> bool {
    let Some(&node) = captures.get(capture) else {
        return false;
    };
    let raw = &ctx.source.text[node.byte_range()];
    match predicate {
        Predicate::Types(types) => symbols.expr_has_type(node, &ctx.source.text, types),
        Predicate::NotTypes(types) => !symbols.expr_has_type(node, &ctx.source.text, types),
        Predicate::Text(expected) => raw == expected,
        Predicate::NotText(forbidden) => raw != forbidden,
        Predicate::Matches(re) => re.is_match(raw),
        Predicate::NotMatches(re) => !re.is_match(raw),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_capture() {
        let rule = AstRule::new(
            "(method_invocation name: (identifier) @name) @hit",
            None,
            HashMap::from([(
                "missing_type".to_string(),
                toml::Value::String("Integer".into()),
            )]),
        );
        assert!(rule.is_err());
    }

    #[test]
    fn compiles_query() {
        assert!(AstRule::new(
            "(binary_expression left: (identifier) @left \"==\" right: (_) @right) @hit",
            None,
            HashMap::new(),
        )
        .is_ok());
    }
}
