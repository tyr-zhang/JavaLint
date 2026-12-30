//! Built-in convention and correctness rules. All checks are syntax-level
//! with lexically scoped same-file type tracking.

use tree_sitter::Node;

use crate::diagnostic::Diagnostic;
use crate::rules::each_node;
use crate::source::{child_of_kind, invoked_name, node_text, simple_name};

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
            Some("Replace == / != with Objects.equals(a, b) or unbox to primitive."),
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
            Some("Inject the credential via environment variable or configuration."),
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
            ctx.report_with_fix(
                "system-out-print",
                node,
                "Use a logger instead of System.out/err.",
                Some("Replace with SLF4J/Logger call (e.g. log.info(...)).".into()),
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
            ctx.report_with_fix(
                "empty-catch",
                block,
                "Empty catch block: handle the exception or rethrow it.",
                Some("Log the exception with context or rethrow it.".into()),
                None,
                out,
            );
        }
    });
}

fn print_stack_trace(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "method_invocation", &mut |node| {
        if invoked_name(node, &ctx.source.text) == Some("printStackTrace") {
            ctx.report_with_fix(
                "print-stack-trace",
                node,
                "Use a logger instead of Throwable.printStackTrace().",
                Some("Log the throwable with a logger (e.g. log.error(\"msg\", e)).".into()),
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
        // Inspect only direct case groups / switch rules of THIS switch_block,
        // never descending into nested switches or anonymous classes.
        let mut has_default = false;
        let mut cursor = block.walk();
        for child in block.children(&mut cursor) {
            if matches!(child.kind(), "switch_block_statement_group" | "switch_rule") {
                let mut gcursor = child.walk();
                for sub in child.children(&mut gcursor) {
                    if sub.kind() == "switch_label" {
                        let mut lcursor = sub.walk();
                        if sub.children(&mut lcursor).any(|t| t.kind() == "default") {
                            has_default = true;
                            break;
                        }
                    }
                }
            }
            if has_default {
                break;
            }
        }
        if !has_default {
            ctx.report_with_fix(
                "switch-without-default",
                block,
                "Switch has no default branch; add one (or cover every enum case explicitly).",
                Some("Add a `default:` branch handling unexpected values.".into()),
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
            let Some(&last) = statements.last() else {
                continue;
            };
            if !always_terminates(last) {
                ctx.report_with_fix(
                    "switch-fallthrough",
                    last,
                    "Switch case may fall through; add break/return/throw.",
                    Some("Add `break;`, `return;`, or `throw` at the end of this case.".into()),
                    None,
                    out,
                );
            }
        }
    });
}

/// Conservative control-flow check: returns true if `node` always exits the
/// enclosing switch case (`break`, `return`, `throw`, `continue`, `yield`,
/// block ending in terminator, or `if/else` where both branches terminate).
fn always_terminates(node: Node<'_>) -> bool {
    match node.kind() {
        "break_statement" | "continue_statement" | "return_statement" | "throw_statement"
        | "yield_statement" => true,
        "block" => {
            let mut cursor = node.walk();
            let last = node
                .children(&mut cursor)
                .filter(|c| c.is_named() && !c.kind().contains("comment"))
                .last();
            last.is_some_and(always_terminates)
        }
        "if_statement" => {
            let Some(consequence) = node.child_by_field_name("consequence") else {
                return false;
            };
            let Some(alternative) = node.child_by_field_name("alternative") else {
                return false;
            };
            always_terminates(consequence) && always_terminates(alternative)
        }
        "try_statement" | "try_with_resources_statement" => {
            if let Some(finally) = child_of_kind(node, "finally_clause") {
                if let Some(block) = child_of_kind(finally, "block") {
                    if always_terminates(block) {
                        return true;
                    }
                }
            }
            let Some(body) = node.child_by_field_name("body") else {
                return false;
            };
            if !always_terminates(body) {
                return false;
            }
            let mut cursor = node.walk();
            let catches: Vec<Node<'_>> = node
                .children(&mut cursor)
                .filter(|c| c.kind() == "catch_clause")
                .collect();
            !catches.is_empty()
                && catches
                    .into_iter()
                    .all(|c| child_of_kind(c, "block").is_some_and(always_terminates))
        }
        _ => false,
    }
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
            ctx.report_with_fix(
                "mutable-static-field",
                field,
                "Static collection is mutable: make it final and unmodifiable (or immutable).",
                Some(
                    "Declare `static final` and initialize with List.of()/Set.of()/Map.of()."
                        .into(),
                ),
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
