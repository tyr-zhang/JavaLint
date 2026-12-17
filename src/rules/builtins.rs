//! Built-in convention and correctness rules. All checks are syntax-level:
//! the boxed-number rule uses declared local types as a light approximation
//! of type information; it never claims full type resolution.

use tree_sitter::Node;

use crate::diagnostic::Diagnostic;
use crate::rules::each_node;
use crate::source::{child_of_kind, invoked_name, node_text, simple_name, walk};

use super::{templates, CheckCtx};

pub fn apply(id: &str, ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    match id {
        "system-out-print" => system_out_print(ctx, out),
        "transactional-annotation" => transactional_annotation(ctx, out),
        "boxed-number-equality" => templates::typed_equality(
            &ctx.settings.options,
            ctx,
            ctx.symbols,
            "boxed-number-equality",
            "Boxed numbers compared with ==/!=; use .equals() or unbox explicitly.",
            out,
        ),
        "empty-catch" => empty_catch(ctx, out),
        "print-stack-trace" => print_stack_trace(ctx, out),
        "hardcoded-credential" => templates::hardcoded_literal(
            &ctx.settings.options,
            "(?i)(password|passwd|secret|token|apikey|api_key)",
            ctx,
            "hardcoded-credential",
            "Hardcoded credential: load it from configuration or a secret store.",
            out,
        ),
        "line-too-long" => line_too_long(ctx, out),
        "switch-without-default" => switch_without_default(ctx, out),
        "switch-fallthrough" => switch_fallthrough(ctx, out),
        "mutable-static-field" => mutable_static_field(ctx, out),
        "todo-comment" => todo_comment(ctx, out),
        other => unreachable!("unknown built-in rule: {other}"),
    }
}

fn system_out_print(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "method_invocation", &mut |node| {
        let text = node_text(node, &ctx.source.text);
        let head = text.split('(').next().unwrap_or(text);
        if head.starts_with("System.out.") || head.starts_with("System.err.") {
            ctx.report(
                "system-out-print",
                node,
                "Use a logger instead of System.out/err.",
                None,
                out,
            );
        }
    });
}

fn transactional_annotation(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    for kind in ["marker_annotation", "annotation"] {
        each_node(ctx.root, kind, &mut |node| {
            let text = node_text(node, &ctx.source.text);
            let name = text
                .trim_start_matches('@')
                .split(['(', ' '])
                .next()
                .unwrap_or("");
            if simple_name(name) == "Transactional" {
                ctx.report(
                    "transactional-annotation",
                    node,
                    "@Transactional found: review transaction boundaries and propagation.",
                    None,
                    out,
                );
            }
        });
    }
}

fn empty_catch(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "catch_clause", &mut |node| {
        let Some(block) = child_of_kind(node, "block") else {
            return;
        };
        let mut cursor = block.walk();
        let has_statement = block
            .children(&mut cursor)
            .any(|child| child.is_named() && !child.kind().contains("comment"));
        if !has_statement {
            ctx.report(
                "empty-catch",
                block,
                "Empty catch block: handle the exception or rethrow it.",
                None,
                out,
            );
        }
    });
}

fn print_stack_trace(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "method_invocation", &mut |node| {
        if invoked_name(node, &ctx.source.text) == Some("printStackTrace") {
            ctx.report(
                "print-stack-trace",
                node,
                "Use a logger instead of Throwable.printStackTrace().",
                None,
                out,
            );
        }
    });
}

fn line_too_long(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    let max = ctx.settings.usize_option("max", 120);
    for line in 1..=ctx.source.line_count() {
        let length = ctx.source.line_text(line).chars().count();
        if length > max {
            ctx.report_at(
                "line-too-long",
                line,
                max + 1,
                format!("Line has {length} characters (max {max})."),
                None,
                out,
            );
        }
    }
}

fn todo_comment(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    for kind in ["line_comment", "block_comment"] {
        each_node(ctx.root, kind, &mut |node| {
            let text = node_text(node, &ctx.source.text);
            if text.contains("TODO") || text.contains("FIXME") {
                ctx.report(
                    "todo-comment",
                    node,
                    "Resolve TODO/FIXME before release.",
                    None,
                    out,
                );
            }
        });
    }
}

fn switch_without_default(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "switch_block", &mut |block| {
        let mut has_default = false;
        walk(block, &mut |node| {
            if node.kind() == "default" {
                has_default = true;
            }
        });
        if !has_default {
            ctx.report(
                "switch-without-default",
                block,
                "Switch has no default branch; add one (or cover every enum case explicitly).",
                None,
                out,
            );
        }
    });
}

fn switch_fallthrough(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "switch_block", &mut |block| {
        let mut groups: Vec<Node<'_>> = Vec::new();
        let mut cursor = block.walk();
        for child in block.children(&mut cursor) {
            if child.kind() == "switch_block_statement_group" {
                groups.push(child);
            }
        }
        for (index, group) in groups.iter().enumerate() {
            if index + 1 == groups.len() {
                continue;
            }
            let mut statements = Vec::new();
            let mut cursor = group.walk();
            for child in group.children(&mut cursor) {
                if child.is_named()
                    && !child.kind().contains("comment")
                    && child.kind() != "switch_label"
                {
                    statements.push(child);
                }
            }
            let Some(last) = statements.last() else {
                continue;
            };
            if !matches!(
                last.kind(),
                "break_statement"
                    | "continue_statement"
                    | "return_statement"
                    | "throw_statement"
                    | "yield_statement"
            ) {
                ctx.report(
                    "switch-fallthrough",
                    *last,
                    "Switch case may fall through; add break/return/throw.",
                    None,
                    out,
                );
            }
        }
    });
}

const MUTABLE_COLLECTIONS: &[&str] = &[
    "List",
    "Set",
    "Map",
    "Collection",
    "Queue",
    "Deque",
    "ArrayList",
    "HashMap",
    "HashSet",
    "LinkedList",
    "TreeMap",
    "TreeSet",
    "Vector",
    "Hashtable",
];

fn mutable_static_field(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "field_declaration", &mut |field| {
        if !has_modifier(field, "static") || has_modifier(field, "final") {
            return;
        }
        let Some(ty) = field.child_by_field_name("type") else {
            return;
        };
        let text = &ctx.source.text[ty.byte_range()];
        let head = text.split('<').next().unwrap_or(text);
        if MUTABLE_COLLECTIONS.contains(&simple_name(head.trim())) {
            ctx.report(
                "mutable-static-field",
                field,
                "Static collection is mutable: make it final and unmodifiable (or immutable).",
                None,
                out,
            );
        }
    });
}

fn has_modifier(node: Node<'_>, name: &str) -> bool {
    let Some(modifiers) = child_of_kind(node, "modifiers") else {
        return false;
    };
    let mut cursor = modifiers.walk();
    let found = modifiers
        .children(&mut cursor)
        .any(|child| child.kind() == name);
    found
}
