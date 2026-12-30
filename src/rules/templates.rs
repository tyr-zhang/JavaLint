//! Parameterised built-in analysers exposed to project rules via `kind`.

use anyhow::{bail, Context, Result};
use regex::Regex;

use crate::diagnostic::Diagnostic;
use crate::source::{child_of_kind, invoked_name, node_text, simple_name};
use crate::symbols::{normalize_type_name, Symbols};

use super::java_rule::call_matches_receiver;
use super::{each_node, CheckCtx};

const WRAPPERS: &[&str] = &[
    "Integer",
    "Long",
    "Short",
    "Byte",
    "Character",
    "Boolean",
    "Float",
    "Double",
];

pub const TEMPLATE_KINDS: &[&str] = &[
    "typed-equality",
    "forbidden-annotation",
    "forbidden-call",
    "forbidden-constructor",
    "hardcoded-literal",
    "line-length",
    "node-length",
    "naming",
    "empty-block",
];

pub struct Params<'a>(&'a toml::Value);

impl<'a> Params<'a> {
    pub fn new(value: &'a toml::Value) -> Self {
        Self(value)
    }

    fn get(&self, key: &str) -> Option<&'a toml::Value> {
        self.0.get(key)
    }

    pub fn strings(&self, key: &str, default: &[&str]) -> Vec<String> {
        match self.get(key) {
            Some(toml::Value::Array(values)) => values
                .iter()
                .filter_map(toml::Value::as_str)
                .map(str::to_string)
                .collect(),
            Some(toml::Value::String(single)) => vec![single.clone()],
            _ => default.iter().map(|value| (*value).to_string()).collect(),
        }
    }

    pub fn string(&self, key: &str, default: &str) -> String {
        self.get(key)
            .and_then(toml::Value::as_str)
            .unwrap_or(default)
            .to_string()
    }

    pub fn usize(&self, key: &str, default: usize) -> usize {
        self.get(key)
            .and_then(toml::Value::as_integer)
            .and_then(|value| usize::try_from(value).ok())
            .unwrap_or(default)
    }

    pub fn boolean(&self, key: &str, default: bool) -> bool {
        self.get(key)
            .and_then(toml::Value::as_bool)
            .unwrap_or(default)
    }

    pub fn regex(&self, key: &str, default: &str) -> Regex {
        let pattern = self
            .get(key)
            .and_then(toml::Value::as_str)
            .unwrap_or(default);
        match Regex::new(pattern) {
            Ok(regex) => regex,
            Err(error) => {
                eprintln!("javalint: invalid regex in {key}: {error}");
                Regex::new("$^").expect("impossible regex")
            }
        }
    }
}

/// Fail early on missing required parameters and invalid regexes.
pub fn validate(kind: &str, params: &toml::Value) -> Result<()> {
    let params = Params::new(params);
    match kind {
        "forbidden-annotation" | "forbidden-call" | "forbidden-constructor" => {
            if params.strings("names", &[]).is_empty() {
                bail!("kind {kind:?} requires a non-empty `names` array");
            }
        }
        "node-length" | "empty-block" => {
            if params.string("node", "").is_empty() {
                bail!("kind {kind:?} requires a `node` kind (e.g. \"method_declaration\")");
            }
        }
        "naming" => {
            if params.string("node", "").is_empty() {
                bail!("kind {kind:?} requires a `node` kind");
            }
            let pattern = params
                .get("pattern")
                .and_then(toml::Value::as_str)
                .with_context(|| format!("kind {kind:?} requires a `pattern` regex string"))?;
            Regex::new(pattern).with_context(|| format!("invalid pattern regex for {kind:?}"))?;
        }
        "hardcoded-literal" => {
            if let Some(pattern) = params.get("name_pattern").and_then(toml::Value::as_str) {
                Regex::new(pattern)
                    .with_context(|| format!("invalid name_pattern for {kind:?}"))?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn apply(
    kind: &str,
    params: &toml::Value,
    rule_id: &str,
    message: &str,
    fix: Option<&str>,
    ctx: &CheckCtx<'_>,
    symbols: &Symbols,
    out: &mut Vec<Diagnostic>,
) {
    match kind {
        "typed-equality" => typed_equality(params, ctx, symbols, rule_id, message, fix, out),
        "forbidden-annotation" => forbidden_annotation(params, ctx, rule_id, message, fix, out),
        "forbidden-call" => forbidden_call(params, ctx, symbols, rule_id, message, fix, out),
        "forbidden-constructor" => forbidden_constructor(params, ctx, rule_id, message, fix, out),
        "hardcoded-literal" => hardcoded_literal(
            params,
            "(?i)(password|passwd|secret|token|apikey|api_key)",
            ctx,
            rule_id,
            message,
            fix,
            out,
        ),
        "line-length" => line_length(params, ctx, rule_id, message, fix, out),
        "node-length" => node_length(params, ctx, rule_id, message, fix, out),
        "naming" => naming(params, ctx, rule_id, message, fix, out),
        "empty-block" => empty_block(params, ctx, rule_id, message, fix, out),
        _ => {}
    }
}

pub fn typed_equality(
    options: &toml::Value,
    ctx: &CheckCtx<'_>,
    symbols: &Symbols,
    rule_id: &str,
    message: &str,
    fix: Option<&str>,
    out: &mut Vec<Diagnostic>,
) {
    let params = Params::new(options);
    let types = params.strings("types", WRAPPERS);
    let operators = params.strings("operators", &["==", "!="]);
    let null_exempt = params.boolean("null_exempt", true);

    each_node(ctx.root, "binary_expression", &mut |node| {
        let mut matched = false;
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if operators.iter().any(|op| op == child.kind()) {
                matched = true;
            }
        }
        if !matched {
            return;
        }
        let (Some(left), Some(right)) = (
            node.child_by_field_name("left"),
            node.child_by_field_name("right"),
        ) else {
            return;
        };
        let left_text = node_text(left, &ctx.source.text);
        let right_text = node_text(right, &ctx.source.text);
        if null_exempt && (left_text.trim() == "null" || right_text.trim() == "null") {
            return;
        }
        if symbols.expr_has_type(left, &ctx.source.text, &types)
            || symbols.expr_has_type(right, &ctx.source.text, &types)
        {
            ctx.report_with_fix(rule_id, node, message, fix.map(str::to_string), None, out);
        }
    });
}

pub fn forbidden_annotation(
    params: &toml::Value,
    ctx: &CheckCtx<'_>,
    rule_id: &str,
    message: &str,
    fix: Option<&str>,
    out: &mut Vec<Diagnostic>,
) {
    let names = Params::new(params).strings("names", &[]);
    for kind in ["marker_annotation", "annotation"] {
        each_node(ctx.root, kind, &mut |node| {
            let text = &ctx.source.text[node.byte_range()];
            let name = text
                .trim_start_matches('@')
                .split(['(', ' '])
                .next()
                .unwrap_or("");
            if names.iter().any(|wanted| wanted == simple_name(name)) {
                ctx.report_with_fix(rule_id, node, message, fix.map(str::to_string), None, out);
            }
        });
    }
}

pub fn forbidden_call(
    params: &toml::Value,
    ctx: &CheckCtx<'_>,
    symbols: &Symbols,
    rule_id: &str,
    message: &str,
    fix: Option<&str>,
    out: &mut Vec<Diagnostic>,
) {
    let options = Params::new(params);
    let names = options.strings("names", &[]);
    let receivers = options.strings("receivers", &[]);
    each_node(ctx.root, "method_invocation", &mut |node| {
        let Some(name) = invoked_name(node, &ctx.source.text) else {
            return;
        };
        if !names.iter().any(|wanted| wanted == name) {
            return;
        }
        if !receivers.is_empty()
            && !call_matches_receiver(node, &ctx.source.text, symbols, &receivers)
        {
            return;
        }
        ctx.report_with_fix(rule_id, node, message, fix.map(str::to_string), None, out);
    });
}

pub fn forbidden_constructor(
    params: &toml::Value,
    ctx: &CheckCtx<'_>,
    rule_id: &str,
    message: &str,
    fix: Option<&str>,
    out: &mut Vec<Diagnostic>,
) {
    let names = Params::new(params).strings("names", &[]);
    each_node(ctx.root, "object_creation_expression", &mut |node| {
        let Some(ty) = node.child_by_field_name("type") else {
            return;
        };
        let simple = normalize_type_name(node_text(ty, &ctx.source.text));
        if names.iter().any(|wanted| wanted == &simple) {
            ctx.report_with_fix(rule_id, node, message, fix.map(str::to_string), None, out);
        }
    });
}

pub fn hardcoded_literal(
    params: &toml::Value,
    default_pattern: &str,
    ctx: &CheckCtx<'_>,
    rule_id: &str,
    message: &str,
    fix: Option<&str>,
    out: &mut Vec<Diagnostic>,
) {
    let regex = Params::new(params).regex("name_pattern", default_pattern);
    each_node(ctx.root, "variable_declarator", &mut |node| {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        if !regex.is_match(&ctx.source.text[name.byte_range()]) {
            return;
        }
        if let Some(value) = node.child_by_field_name("value") {
            if value.kind() == "string_literal" {
                ctx.report_with_fix(rule_id, node, message, fix.map(str::to_string), None, out);
            }
        }
    });
}

pub fn line_length(
    params: &toml::Value,
    ctx: &CheckCtx<'_>,
    rule_id: &str,
    message: &str,
    fix: Option<&str>,
    out: &mut Vec<Diagnostic>,
) {
    let max = Params::new(params).usize("max", 120);
    for line in 1..=ctx.source.line_count() {
        let length = ctx.source.line_text(line).chars().count();
        if length > max {
            ctx.report_at_with_fix(
                rule_id,
                line,
                max + 1,
                if message.is_empty() {
                    format!("Line has {length} characters (max {max}).")
                } else {
                    message.to_string()
                },
                fix.map(str::to_string),
                None,
                out,
            );
        }
    }
}

pub fn node_length(
    params: &toml::Value,
    ctx: &CheckCtx<'_>,
    rule_id: &str,
    message: &str,
    fix: Option<&str>,
    out: &mut Vec<Diagnostic>,
) {
    let options = Params::new(params);
    let kind = options.string("node", "");
    let max = options.usize("max", 50);
    each_node(ctx.root, &kind, &mut |node| {
        let start = ctx.source.line_col(node.start_byte()).0;
        let end = ctx.source.line_col(node.end_byte()).0;
        if end + 1 > start + max {
            ctx.report_with_fix(rule_id, node, message, fix.map(str::to_string), None, out);
        }
    });
}

pub fn naming(
    params: &toml::Value,
    ctx: &CheckCtx<'_>,
    rule_id: &str,
    message: &str,
    fix: Option<&str>,
    out: &mut Vec<Diagnostic>,
) {
    let options = Params::new(params);
    let kind = options.string("node", "");
    let field = options.string("field", "name");
    let regex = options.regex("pattern", "");
    each_node(ctx.root, &kind, &mut |node| {
        let name_node = node
            .child_by_field_name(&field)
            .or_else(|| child_of_kind(node, "identifier"));
        let Some(name_node) = name_node else {
            return;
        };
        if name_node.kind() != "identifier" {
            return;
        }
        let name = node_text(name_node, &ctx.source.text);
        if !regex.is_match(name) {
            ctx.report_with_fix(
                rule_id,
                name_node,
                message,
                fix.map(str::to_string),
                None,
                out,
            );
        }
    });
}

pub fn empty_block(
    params: &toml::Value,
    ctx: &CheckCtx<'_>,
    rule_id: &str,
    message: &str,
    fix: Option<&str>,
    out: &mut Vec<Diagnostic>,
) {
    let kind = Params::new(params).string("node", "");
    each_node(ctx.root, &kind, &mut |node| {
        let Some(block) = child_of_kind(node, "block") else {
            return;
        };
        let mut cursor = block.walk();
        let has_statement = block
            .children(&mut cursor)
            .any(|child| child.is_named() && !child.kind().contains("comment"));
        if !has_statement {
            ctx.report_with_fix(rule_id, block, message, fix.map(str::to_string), None, out);
        }
    });
}
