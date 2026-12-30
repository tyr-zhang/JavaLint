//! `kind = "pattern"` rules: Semgrep-style Java code pattern matching.
//!
//! Write Java code snippets with metavariables (`$A`, `$B`) and variadic
//! wildcards (`$...` / `$...ARGS`), plus optional `where` predicates:
//! - `<VAR>_type` / `<VAR>_not_type` (scoped declared/inferred Java types)
//! - `<VAR>_text` / `<VAR>_not_text`
//! - `<VAR>_matches` / `<VAR>_not_matches`
//!
//! Both `message` and `fix` interpolate `$VAR` with the matched source text.

use std::collections::HashMap;

use anyhow::{bail, Context, Result};
use regex::Regex;
use tree_sitter::Node;

use crate::diagnostic::Diagnostic;
use crate::source::{new_parser, node_text, walk};
use crate::symbols::Symbols;

use super::CheckCtx;

const META_PREFIX: &str = "__JL_META_";
const ELLIPSIS_PREFIX: &str = "__JL_ELLIPSIS";

#[derive(Debug, Clone)]
enum PatNode {
    Meta(String),
    Ellipsis,
    Node {
        kind: String,
        /// Exact token text for leaf nodes (when `children` is empty).
        text: Option<String>,
        children: Vec<PatNode>,
        /// True for comma-separated list nodes (`argument_list`, etc.) where `,` tokens are ignored.
        is_list: bool,
    },
}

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
pub struct PatternRule {
    patterns: Vec<PatNode>,
    predicates: Vec<(String, Predicate)>,
}

impl PatternRule {
    pub fn new(
        raw_patterns: Vec<String>,
        where_clause: HashMap<String, toml::Value>,
    ) -> Result<Self> {
        if raw_patterns.is_empty() {
            bail!("kind \"pattern\" requires `pattern` or `patterns`");
        }
        let mut patterns = Vec::with_capacity(raw_patterns.len());
        let mut declared_vars: Vec<String> = Vec::new();
        for raw in &raw_patterns {
            let (pat, vars) = compile_pattern(raw)?;
            for v in vars {
                if !declared_vars.contains(&v) {
                    declared_vars.push(v);
                }
            }
            patterns.push(pat);
        }
        let predicates = parse_predicates(where_clause, &declared_vars)?;
        Ok(Self {
            patterns,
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
        let text = &ctx.source.text;
        walk(ctx.root, &mut |node| {
            for pat in &self.patterns {
                let mut bindings: HashMap<String, Node<'_>> = HashMap::new();
                if match_node(pat, node, text, &mut bindings)
                    && self
                        .predicates
                        .iter()
                        .all(|(var, pred)| eval_predicate(pred, var, &bindings, text, symbols))
                {
                    let rendered_msg = interpolate(message, &bindings, text);
                    let rendered_fix = fix.map(|f| interpolate(f, &bindings, text));
                    ctx.report_with_fix(rule_id, node, rendered_msg, rendered_fix, None, out);
                    break;
                }
            }
        });
    }
}

fn compile_pattern(raw: &str) -> Result<(PatNode, Vec<String>)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("pattern must not be empty");
    }
    let (rewritten, vars) = rewrite_metavars(trimmed);
    let mut parser = new_parser();

    // Try parsing the pattern in decreasingly specific Java syntactic contexts.
    let candidates: Vec<(String, WrapperKind)> = vec![
        (
            format!("class __JL_W {{ void __JL_M() {{ Object __JL_V = {rewritten}; }} }}"),
            WrapperKind::Expr,
        ),
        (
            format!("class __JL_W {{ void __JL_M() {{ {rewritten} }} }}"),
            WrapperKind::Stmt,
        ),
        (
            format!("class __JL_W {{ void __JL_M() {{ {rewritten}; }} }}"),
            WrapperKind::Stmt,
        ),
        (
            format!("class __JL_W {{ {rewritten} }}"),
            WrapperKind::Member,
        ),
        (rewritten.clone(), WrapperKind::TopLevel),
    ];

    for (code, wrapper) in candidates {
        let Some(tree) = parser.parse(&code, None) else {
            continue;
        };
        if tree.root_node().has_error() {
            continue;
        }
        if let Some(extracted) = extract_wrapped(tree.root_node(), wrapper) {
            return Ok((build_pat_node(extracted, &code), vars));
        }
    }
    bail!("could not parse Java pattern: {raw:?}")
}

#[derive(Clone, Copy)]
enum WrapperKind {
    Expr,
    Stmt,
    Member,
    TopLevel,
}

fn extract_wrapped<'a>(root: Node<'a>, kind: WrapperKind) -> Option<Node<'a>> {
    match kind {
        WrapperKind::Expr => {
            let mut found = None;
            walk(root, &mut |n| {
                if found.is_none() && n.kind() == "variable_declarator" {
                    found = n.child_by_field_name("value");
                }
            });
            found
        }
        WrapperKind::Stmt => {
            let mut found = None;
            walk(root, &mut |n| {
                if found.is_none() && n.kind() == "method_declaration" {
                    if let Some(body) = n.child_by_field_name("body") {
                        let mut cursor = body.walk();
                        found = body.children(&mut cursor).find(|c| c.is_named());
                    }
                }
            });
            found
        }
        WrapperKind::Member => {
            let mut found = None;
            walk(root, &mut |n| {
                if found.is_none() && n.kind() == "class_body" {
                    let mut cursor = n.walk();
                    found = n.children(&mut cursor).find(|c| c.is_named());
                }
            });
            found
        }
        WrapperKind::TopLevel => {
            let mut cursor = root.walk();
            let found = root.children(&mut cursor).find(|c| c.is_named());
            found
        }
    }
}

fn rewrite_metavars(raw: &str) -> (String, Vec<String>) {
    let ellipsis_re = Regex::new(r"\$\.\.\.([A-Z][A-Z0-9_]*)?").expect("valid ellipsis regex");
    let meta_re = Regex::new(r"\$([A-Z][A-Z0-9_]*)").expect("valid meta regex");
    let step1 = ellipsis_re.replace_all(raw, ELLIPSIS_PREFIX);
    let mut vars = Vec::new();
    let step2 = meta_re.replace_all(&step1, |caps: &regex::Captures<'_>| {
        let name = caps[1].to_string();
        if !vars.contains(&name) {
            vars.push(name.clone());
        }
        format!("{META_PREFIX}{name}__")
    });
    (step2.into_owned(), vars)
}

fn is_list_kind(kind: &str) -> bool {
    matches!(
        kind,
        "argument_list" | "formal_parameters" | "array_initializer" | "type_arguments"
    )
}

fn is_significant_child(node: Node<'_>, parent_is_list: bool) -> bool {
    let kind = node.kind();
    if kind.contains("comment") {
        return false;
    }
    if parent_is_list {
        // Inside argument_list etc., ignore `(`, `)`, `,` so `$...` matches 0..N items cleanly.
        return node.is_named();
    }
    if node.is_named() {
        return true;
    }
    // Keep operators and keywords; ignore pure grouping punctuation like `;` where optional.
    !matches!(kind, "(" | ")" | "{" | "}" | "," | ";")
}

fn build_pat_node(node: Node<'_>, code: &str) -> PatNode {
    let raw = node_text(node, code);
    if node.kind() == "identifier" {
        if raw.starts_with(ELLIPSIS_PREFIX) {
            return PatNode::Ellipsis;
        }
        if let Some(rest) = raw.strip_prefix(META_PREFIX) {
            if let Some(name) = rest.strip_suffix("__") {
                return PatNode::Meta(name.to_string());
            }
        }
    }

    let is_list = is_list_kind(node.kind());
    let mut children = Vec::new();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if is_significant_child(child, is_list) {
            children.push(build_pat_node(child, code));
        }
    }

    // Unwrap single-child expression_statement if the inner node is directly an ellipsis or meta.
    let text = if children.is_empty() {
        Some(raw.to_string())
    } else {
        None
    };

    PatNode::Node {
        kind: node.kind().to_string(),
        text,
        children,
        is_list,
    }
}

fn match_node<'tree>(
    pat: &PatNode,
    node: Node<'tree>,
    text: &str,
    bindings: &mut HashMap<String, Node<'tree>>,
) -> bool {
    match pat {
        PatNode::Ellipsis => true,
        PatNode::Meta(name) => {
            if let Some(existing) = bindings.get(name) {
                node_text(*existing, text).trim() == node_text(node, text).trim()
            } else {
                bindings.insert(name.clone(), node);
                true
            }
        }
        PatNode::Node {
            kind,
            text: expected_text,
            children: pat_children,
            is_list,
        } => {
            if node.kind() != kind {
                return false;
            }
            if pat_children.is_empty() {
                return expected_text
                    .as_deref()
                    .is_none_or(|exp| node_text(node, text) == exp);
            }
            let mut cursor = node.walk();
            let actual_children: Vec<Node<'tree>> = node
                .children(&mut cursor)
                .filter(|c| is_significant_child(*c, *is_list))
                .collect();
            match_sequence(pat_children, &actual_children, text, bindings)
        }
    }
}

fn match_sequence<'tree>(
    pats: &[PatNode],
    nodes: &[Node<'tree>],
    text: &str,
    bindings: &mut HashMap<String, Node<'tree>>,
) -> bool {
    if pats.is_empty() {
        return nodes.is_empty();
    }
    if matches!(pats[0], PatNode::Ellipsis) {
        // Match 0..=nodes.len() items.
        for skip in 0..=nodes.len() {
            let mut trial = bindings.clone();
            if match_sequence(&pats[1..], &nodes[skip..], text, &mut trial) {
                *bindings = trial;
                return true;
            }
        }
        return false;
    }
    if nodes.is_empty() {
        return false;
    }
    let mut trial = bindings.clone();
    if match_node(&pats[0], nodes[0], text, &mut trial)
        && match_sequence(&pats[1..], &nodes[1..], text, &mut trial)
    {
        *bindings = trial;
        return true;
    }
    false
}

fn parse_predicates(
    clause: HashMap<String, toml::Value>,
    vars: &[String],
) -> Result<Vec<(String, Predicate)>> {
    let mut out = Vec::new();
    for (key, value) in clause {
        let (var, pred) = if let Some(name) = key.strip_suffix("_not_type") {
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
                "unknown predicate {key:?} (use <VAR>_type, _not_type, _text, _not_text, _matches, or _not_matches)"
            );
        };
        if !vars.iter().any(|v| v == var) {
            bail!("where.{key} refers to unknown metavariable ${var}");
        }
        out.push((var.to_string(), pred));
    }
    Ok(out)
}

fn eval_predicate(
    pred: &Predicate,
    var: &str,
    bindings: &HashMap<String, Node<'_>>,
    text: &str,
    symbols: &Symbols,
) -> bool {
    let Some(&node) = bindings.get(var) else {
        return false;
    };
    let raw = node_text(node, text).trim();
    match pred {
        Predicate::Types(types) => symbols.expr_has_type(node, text, types),
        Predicate::NotTypes(types) => !symbols.expr_has_type(node, text, types),
        Predicate::Text(expected) => raw == expected,
        Predicate::NotText(forbidden) => raw != forbidden,
        Predicate::Matches(re) => re.is_match(raw),
        Predicate::NotMatches(re) => !re.is_match(raw),
    }
}

fn interpolate(template: &str, bindings: &HashMap<String, Node<'_>>, text: &str) -> String {
    let mut result = template.to_string();
    // Replace longer variable names first to avoid `$A` clobbering `$AB`.
    let mut keys: Vec<&String> = bindings.keys().collect();
    keys.sort_by_key(|a| std::cmp::Reverse(a.len()));
    for key in keys {
        if let Some(node) = bindings.get(key) {
            result = result.replace(&format!("${key}"), node_text(*node, text).trim());
        }
    }
    result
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RuleSettings;
    use crate::source::{parse, SourceFile};

    #[test]
    fn matches_string_equality_and_interpolates_fix() {
        let src = concat!(
            "class Demo {\n",
            "  void f(String a, int x) {\n",
            "    if (a == \"admin\") {}\n",
            "    if (a == null) {}\n",
            "    if (x == 1) {}\n",
            "  }\n",
            "}\n",
        );
        let source = SourceFile::new("Demo.java".into(), src.into());
        let parsed = parse(&source);
        let symbols = Symbols::collect(parsed.tree.root_node(), &source.text);
        let settings = RuleSettings::default();
        let ctx = CheckCtx {
            source: &source,
            root: parsed.tree.root_node(),
            settings: &settings,
            symbols: &symbols,
            java_version: None,
        };
        let where_clause = HashMap::from([
            ("A_type".into(), toml::Value::String("String".into())),
            ("B_not_text".into(), toml::Value::String("null".into())),
        ]);
        let rule = PatternRule::new(vec!["$A == $B".into()], where_clause).unwrap();
        let mut out = Vec::new();
        rule.check(
            "str-eq",
            "Avoid $A == $B",
            Some("Use Objects.equals($A, $B)"),
            &ctx,
            &symbols,
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].line, 3);
        assert_eq!(out[0].message, "Avoid a == \"admin\"");
        assert_eq!(
            out[0].fix.as_deref(),
            Some("Use Objects.equals(a, \"admin\")")
        );
    }

    #[test]
    fn matches_variadic_call_pattern() {
        let src = "class A { void f() { Thread.sleep(100); Thread.sleep(100, 50); } }\n";
        let source = SourceFile::new("A.java".into(), src.into());
        let parsed = parse(&source);
        let symbols = Symbols::collect(parsed.tree.root_node(), &source.text);
        let settings = RuleSettings::default();
        let ctx = CheckCtx {
            source: &source,
            root: parsed.tree.root_node(),
            settings: &settings,
            symbols: &symbols,
            java_version: None,
        };
        let rule = PatternRule::new(vec!["Thread.sleep($...)".into()], HashMap::new()).unwrap();
        let mut out = Vec::new();
        rule.check("no-sleep", "no sleep", None, &ctx, &symbols, &mut out);
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn enforces_repeated_metavariable_equality() {
        let src = "class A { void f(int a, int b) { if (a == a) {} if (a == b) {} } }\n";
        let source = SourceFile::new("A.java".into(), src.into());
        let parsed = parse(&source);
        let symbols = Symbols::collect(parsed.tree.root_node(), &source.text);
        let settings = RuleSettings::default();
        let ctx = CheckCtx {
            source: &source,
            root: parsed.tree.root_node(),
            settings: &settings,
            symbols: &symbols,
            java_version: None,
        };
        let rule = PatternRule::new(vec!["$X == $X".into()], HashMap::new()).unwrap();
        let mut out = Vec::new();
        rule.check("self-eq", "self comparison", None, &ctx, &symbols, &mut out);
        assert_eq!(out.len(), 1);
    }
}
