//! Built-in convention and correctness rules. All checks are syntax-level
//! with lexically scoped same-file type tracking.

use tree_sitter::Node;

use crate::diagnostic::Diagnostic;
use crate::rules::each_node;
use crate::source::{child_of_kind, invoked_name, node_text, simple_name};

use super::{definite, templates, CheckCtx};

pub fn apply(id: &str, ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    match id {
        "string-equality" => string_equality(ctx, out),
        "boxed-number-equality" => templates::typed_equality(
            &ctx.settings.options,
            ctx,
            ctx.symbols,
            "boxed-number-equality",
            "Boxed numbers compared with ==/!=; use .equals() or unbox explicitly.",
            Some("Replace == / != with Objects.equals(a, b) or unbox to primitive."),
            out,
        ),
        "self-comparison" => self_comparison(ctx, out),
        "bigdecimal-double-constructor" => bigdecimal_double_constructor(ctx, out),
        "bigdecimal-equals" => bigdecimal_equals(ctx, out),
        "bigdecimal-ignored-result" => definite::bigdecimal_ignored_result(ctx, out),
        "bigdecimal-divide-without-rounding" => {
            definite::bigdecimal_divide_without_rounding(ctx, out)
        }
        "division-by-zero" => definite::division_by_zero(ctx, out),
        "integer-overflow" => definite::integer_overflow(ctx, out),
        "empty-catch" => empty_catch(ctx, out),
        "return-in-finally" => return_in_finally(ctx, out),
        "exception-lost" => definite::exception_lost(ctx, out),
        "switch-fallthrough" => switch_fallthrough(ctx, out),
        "collection-remove-in-foreach" => collection_remove_in_foreach(ctx, out),
        "equals-without-hashcode" => equals_without_hashcode(ctx, out),
        "inverted-null-check" => inverted_null_check(ctx, out),
        "nullable-unboxing" => definite::nullable_unboxing(ctx, out),
        "private-spring-aop" => private_spring_aop(ctx, out),
        "mutable-static-field" => mutable_static_field(ctx, out),
        "java-version-feature" => java_version_feature(ctx, out),
        // Style / convention / security rules (enabled by default; disable in rule_files)
        "system-out-print" => system_out_print(ctx, out),
        "transactional-annotation" => transactional_annotation(ctx, out),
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
        "todo-comment" => todo_comment(ctx, out),
        other => unreachable!("unknown built-in rule: {other}"),
    }
}

fn string_equality(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    let mut table = toml::map::Map::new();
    table.insert(
        "types".into(),
        toml::Value::Array(vec![toml::Value::String("String".into())]),
    );
    templates::typed_equality(
        &toml::Value::Table(table),
        ctx,
        ctx.symbols,
        "string-equality",
        "Compare strings with equals(), not ==/!=.",
        Some("Use Objects.equals(a, b) or a.equals(b)."),
        out,
    );
}

pub(super) fn normalize_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

const BIGDECIMAL_VALUE_OPS: &[&str] = &[
    "add",
    "subtract",
    "multiply",
    "divide",
    "divideToIntegralValue",
    "remainder",
    "pow",
    "abs",
    "negate",
    "plus",
    "minus",
    "max",
    "min",
    "movePointLeft",
    "movePointRight",
    "scaleByPowerOfTen",
    "setScale",
    "stripTrailingZeros",
    "round",
    "ulp",
    "sqrt",
];

pub(super) fn expr_type_at(node: Node<'_>, ctx: &CheckCtx<'_>) -> Option<String> {
    let text = &ctx.source.text;
    match node.kind() {
        "identifier" => ctx
            .symbols
            .type_of_at(node_text(node, text), node.start_byte())
            .map(str::to_string),
        "field_access" => {
            let field = node.child_by_field_name("field")?;
            let field_name = node_text(field, text);
            if node
                .child_by_field_name("object")
                .is_some_and(|obj| simple_name(node_text(obj, text)) == "BigDecimal")
                && matches!(field_name, "ZERO" | "ONE" | "TEN")
            {
                return Some("BigDecimal".into());
            }
            ctx.symbols
                .type_of_at(field_name, node.start_byte())
                .map(str::to_string)
        }
        "object_creation_expression" => {
            let ty = node.child_by_field_name("type")?;
            Some(simple_name(node_text(ty, text).trim()).to_string())
        }
        "method_invocation" => {
            if let (Some(obj), Some(name)) = (
                node.child_by_field_name("object"),
                node.child_by_field_name("name"),
            ) {
                let method = node_text(name, text);
                if let Some(owner) = expr_type_at(obj, ctx) {
                    if simple_name(&owner) == "BigDecimal" && BIGDECIMAL_VALUE_OPS.contains(&method)
                    {
                        return Some("BigDecimal".into());
                    }
                }
            }
            ctx.symbols.expr_type(node, text)
        }
        "parenthesized_expression" => {
            let mut cursor = node.walk();
            let inner = node.children(&mut cursor).find(|c| c.is_named())?;
            expr_type_at(inner, ctx)
        }
        "cast_expression" => node.child_by_field_name("type").map(|ty| {
            simple_name(node_text(ty, text).split('<').next().unwrap_or("").trim()).to_string()
        }),
        _ => ctx.symbols.expr_type(node, text),
    }
}

fn self_comparison(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    // 1. Binary comparison: `x == x`, `x != x` (excluding float/double NaN check), `x < x`, etc.
    each_node(ctx.root, "binary_expression", &mut |node| {
        let Some(left) = node.child_by_field_name("left") else {
            return;
        };
        let Some(right) = node.child_by_field_name("right") else {
            return;
        };
        let Some(op) = node.child_by_field_name("operator") else {
            return;
        };
        let op_text = node_text(op, &ctx.source.text);
        if !matches!(op_text, "==" | "!=" | "<" | "<=" | ">" | ">=") {
            return;
        }
        let lt = normalize_ws(node_text(left, &ctx.source.text));
        let rt = normalize_ws(node_text(right, &ctx.source.text));
        if lt.is_empty() || lt != rt {
            return;
        }
        // Allow `d != d` on float/double (classic NaN check idiom).
        if op_text == "!=" {
            let ty = expr_type_at(left, ctx);
            if matches!(ty.as_deref(), Some("double" | "Double" | "float" | "Float")) {
                return;
            }
        }
        ctx.report_with_fix(
            "self-comparison",
            node,
            format!("Comparing `{lt}` with itself (`{op_text}`) is always constant."),
            Some("Check whether you meant to compare two different variables or fields.".into()),
            None,
            out,
        );
    });

    // 2. `x.equals(x)` and `Objects.equals(x, x)`
    each_node(ctx.root, "method_invocation", &mut |node| {
        if invoked_name(node, &ctx.source.text) != Some("equals") {
            return;
        }
        let Some(args) = child_of_kind(node, "argument_list") else {
            return;
        };
        let mut cursor = args.walk();
        let arg_nodes: Vec<Node<'_>> = args
            .children(&mut cursor)
            .filter(|c| c.is_named() && !c.kind().contains("comment"))
            .collect();
        if arg_nodes.len() == 1 {
            if let Some(obj) = node.child_by_field_name("object") {
                let ot = normalize_ws(node_text(obj, &ctx.source.text));
                let at = normalize_ws(node_text(arg_nodes[0], &ctx.source.text));
                if !ot.is_empty() && ot == at {
                    ctx.report_with_fix(
                        "self-comparison",
                        node,
                        format!("Calling `{ot}.equals({at})` compares an expression with itself."),
                        Some(
                            "Verify whether the receiver or argument should be a different value."
                                .into(),
                        ),
                        None,
                        out,
                    );
                }
            }
        } else if arg_nodes.len() == 2 {
            let a = normalize_ws(node_text(arg_nodes[0], &ctx.source.text));
            let b = normalize_ws(node_text(arg_nodes[1], &ctx.source.text));
            if !a.is_empty() && a == b {
                ctx.report_with_fix(
                    "self-comparison",
                    node,
                    format!("Comparing `{a}` with itself in `equals({a}, {b})`."),
                    Some(
                        "Verify whether one of the arguments should be a different variable."
                            .into(),
                    ),
                    None,
                    out,
                );
            }
        }
    });

    // 3. Self-assignment: `x = x` (excluding `this.x = x`)
    each_node(ctx.root, "assignment_expression", &mut |node| {
        let Some(left) = node.child_by_field_name("left") else {
            return;
        };
        let Some(right) = node.child_by_field_name("right") else {
            return;
        };
        let Some(op) = node.child_by_field_name("operator") else {
            return;
        };
        if node_text(op, &ctx.source.text) != "=" {
            return;
        }
        if left.kind() == "identifier"
            && right.kind() == "identifier"
            && node_text(left, &ctx.source.text) == node_text(right, &ctx.source.text)
        {
            let name = node_text(left, &ctx.source.text);
            ctx.report_with_fix(
                "self-comparison",
                node,
                format!("Self-assignment `{name} = {name}` has no effect."),
                Some(format!("Did you mean `this.{name} = {name}`?")),
                None,
                out,
            );
        }
    });
}

fn bigdecimal_double_constructor(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "object_creation_expression", &mut |node| {
        let Some(ty) = node.child_by_field_name("type") else {
            return;
        };
        if simple_name(node_text(ty, &ctx.source.text).trim()) != "BigDecimal" {
            return;
        }
        let Some(args) = child_of_kind(node, "argument_list") else {
            return;
        };
        let mut cursor = args.walk();
        let first_arg = args
            .children(&mut cursor)
            .find(|c| c.is_named() && !c.kind().contains("comment"));
        let Some(arg) = first_arg else {
            return;
        };
        let is_float_lit = arg.kind() == "decimal_floating_point_literal"
            || (arg.kind() == "unary_expression"
                && child_of_kind(arg, "decimal_floating_point_literal").is_some());
        let arg_ty = expr_type_at(arg, ctx);
        let is_float_var = matches!(
            arg_ty.as_deref(),
            Some("double" | "Double" | "float" | "Float")
        );
        if is_float_lit || is_float_var {
            let arg_text = node_text(arg, &ctx.source.text);
            ctx.report_with_fix(
                "bigdecimal-double-constructor",
                node,
                format!("`new BigDecimal({arg_text})` introduces binary floating-point precision errors."),
                Some(format!("Use `BigDecimal.valueOf({arg_text})` or `new BigDecimal(\"{arg_text}\")`.")),
                None,
                out,
            );
        }
    });
}

fn bigdecimal_equals(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "method_invocation", &mut |node| {
        if invoked_name(node, &ctx.source.text) != Some("equals") {
            return;
        }
        let Some(obj) = node.child_by_field_name("object") else {
            return;
        };
        let Some(args) = child_of_kind(node, "argument_list") else {
            return;
        };
        let mut cursor = args.walk();
        let arg_count = args
            .children(&mut cursor)
            .filter(|c| c.is_named() && !c.kind().contains("comment"))
            .count();
        if arg_count != 1 {
            return;
        }
        let obj_text = node_text(obj, &ctx.source.text);
        let is_bd = expr_type_at(obj, ctx)
            .as_deref()
            .is_some_and(|t| simple_name(t) == "BigDecimal")
            || obj_text.starts_with("BigDecimal.");
        if is_bd {
            ctx.report_with_fix(
                "bigdecimal-equals",
                node,
                "BigDecimal.equals() compares scale (e.g. 1.0 != 1.00), not numeric equality.",
                Some("Use `a.compareTo(b) == 0` for numeric BigDecimal equality.".into()),
                None,
                out,
            );
        }
    });
}

fn return_in_finally(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "finally_clause", &mut |clause| {
        walk_skipping_nested_scopes(clause, &mut |node| {
            if matches!(node.kind(), "return_statement" | "throw_statement") {
                ctx.report_with_fix(
                    "return-in-finally",
                    node,
                    "`return` or `throw` inside `finally` silently discards exceptions thrown in `try`/`catch`.",
                    Some("Move the `return`/`throw` out of the `finally` block.".into()),
                    None,
                    out,
                );
            }
        });
    });
}

pub(super) fn walk_skipping_nested_scopes<'tree>(
    node: Node<'tree>,
    visit: &mut impl FnMut(Node<'tree>),
) {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if matches!(
            child.kind(),
            "lambda_expression" | "class_declaration" | "object_creation_expression"
        ) {
            continue;
        }
        visit(child);
        walk_skipping_nested_scopes(child, visit);
    }
}

const COLLECTION_MUTATORS: &[&str] =
    &["remove", "removeAll", "retainAll", "add", "addAll", "clear"];

fn collection_remove_in_foreach(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "enhanced_for_statement", &mut |loop_node| {
        let Some(value) = loop_node.child_by_field_name("value") else {
            return;
        };
        let Some(body) = loop_node.child_by_field_name("body") else {
            return;
        };
        let col_name = normalize_ws(node_text(value, &ctx.source.text));
        if col_name.is_empty() || !matches!(value.kind(), "identifier" | "field_access") {
            return;
        }
        walk_skipping_nested_scopes(body, &mut |node| {
            if node.kind() != "method_invocation" {
                return;
            }
            let Some(method) = invoked_name(node, &ctx.source.text) else {
                return;
            };
            if !COLLECTION_MUTATORS.contains(&method) {
                return;
            }
            let Some(obj) = node.child_by_field_name("object") else {
                return;
            };
            if normalize_ws(node_text(obj, &ctx.source.text)) != col_name {
                return;
            }
            // If immediately followed by `break;` or `return;` in the same block, loop exits before next().
            if followed_by_loop_exit(node) {
                return;
            }
            ctx.report_with_fix(
                "collection-remove-in-foreach",
                node,
                format!("Mutating `{col_name}.{method}(...)` inside a for-each loop over `{col_name}` throws ConcurrentModificationException."),
                Some("Use `Iterator.remove()`, `Collection.removeIf(...)`, or collect items to remove after the loop.".into()),
                None,
                out,
            );
        });
    });
}

fn followed_by_loop_exit(call: Node<'_>) -> bool {
    let mut stmt = call;
    while let Some(parent) = stmt.parent() {
        if parent.kind() == "block" {
            let mut next = stmt.next_named_sibling();
            while let Some(sib) = next {
                if !sib.kind().contains("comment") {
                    return matches!(
                        sib.kind(),
                        "break_statement" | "return_statement" | "throw_statement"
                    );
                }
                next = sib.next_named_sibling();
            }
            return false;
        }
        stmt = parent;
    }
    false
}

fn equals_without_hashcode(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "class_declaration", &mut |cls| {
        let Some(body) = child_of_kind(cls, "class_body") else {
            return;
        };
        let mut equals_node: Option<Node<'_>> = None;
        let mut hashcode_node: Option<Node<'_>> = None;
        let mut cursor = body.walk();
        for child in body.children(&mut cursor) {
            if child.kind() != "method_declaration" {
                continue;
            }
            let Some(name_node) = child.child_by_field_name("name") else {
                continue;
            };
            let name = node_text(name_node, &ctx.source.text);
            let Some(params) = child.child_by_field_name("parameters") else {
                continue;
            };
            let mut pcur = params.walk();
            let param_nodes: Vec<Node<'_>> = params
                .children(&mut pcur)
                .filter(|c| c.kind() == "formal_parameter")
                .collect();
            if name == "equals" && param_nodes.len() == 1 {
                if let Some(ty) = param_nodes[0].child_by_field_name("type") {
                    if simple_name(node_text(ty, &ctx.source.text).trim()) == "Object" {
                        equals_node = Some(child);
                    }
                }
            } else if name == "hashCode" && param_nodes.is_empty() {
                hashcode_node = Some(child);
            }
        }
        match (equals_node, hashcode_node) {
            (Some(eq), None) => ctx.report_with_fix(
                "equals-without-hashcode",
                eq,
                "Class overrides `equals(Object)` without overriding `hashCode()`, breaking HashMap/HashSet.",
                Some("Implement a matching `hashCode()` using the same fields as `equals()` (e.g. Objects.hash(...)).".into()),
                None,
                out,
            ),
            (None, Some(hc)) => ctx.report_with_fix(
                "equals-without-hashcode",
                hc,
                "Class overrides `hashCode()` without overriding `equals(Object)`, breaking HashMap/HashSet.",
                Some("Implement a matching `equals(Object)` consistent with `hashCode()`.".into()),
                None,
                out,
            ),
            _ => {}
        }
    });
}

fn inverted_null_check(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "binary_expression", &mut |node| {
        let Some(op) = node.child_by_field_name("operator") else {
            return;
        };
        let op_text = node_text(op, &ctx.source.text);
        if !matches!(op_text, "&&" | "||") {
            return;
        }
        let Some(left) = node.child_by_field_name("left") else {
            return;
        };
        let Some(right) = node.child_by_field_name("right") else {
            return;
        };
        let Some((var, is_eq_null)) = extract_null_check(left, &ctx.source.text) else {
            return;
        };
        // `x == null && x.foo()` or `x != null || x.foo()` => guaranteed NPE when right evaluates!
        let guaranteed_null_on_right =
            (op_text == "&&" && is_eq_null) || (op_text == "||" && !is_eq_null);
        if guaranteed_null_on_right && dereferences_var(right, &var, &ctx.source.text) {
            let suggestion = if op_text == "&&" {
                format!("Did you mean `{var} != null && ...` or `{var} == null || ...`?")
            } else {
                format!("Did you mean `{var} == null || ...` or `{var} != null && ...`?")
            };
            ctx.report_with_fix(
                "inverted-null-check",
                node,
                format!("Inverted null check: `{var}` is guaranteed to be null when the right side of `{op_text}` executes (NullPointerException)."),
                Some(suggestion),
                None,
                out,
            );
        }
    });
}

fn extract_null_check(node: Node<'_>, source: &str) -> Option<(String, bool)> {
    let inner = if node.kind() == "parenthesized_expression" {
        let mut cursor = node.walk();
        let found = node.children(&mut cursor).find(|c| c.is_named())?;
        found
    } else {
        node
    };
    if inner.kind() != "binary_expression" {
        return None;
    }
    let op = node_text(inner.child_by_field_name("operator")?, source);
    let is_eq = match op {
        "==" => true,
        "!=" => false,
        _ => return None,
    };
    let left = inner.child_by_field_name("left")?;
    let right = inner.child_by_field_name("right")?;
    if right.kind() == "null_literal" && matches!(left.kind(), "identifier" | "field_access") {
        Some((normalize_ws(node_text(left, source)), is_eq))
    } else if left.kind() == "null_literal" && matches!(right.kind(), "identifier" | "field_access")
    {
        Some((normalize_ws(node_text(right, source)), is_eq))
    } else {
        None
    }
}

fn dereferences_var(node: Node<'_>, var: &str, source: &str) -> bool {
    let mut found = false;
    each_node(node, "method_invocation", &mut |call| {
        if let Some(obj) = call.child_by_field_name("object") {
            if normalize_ws(node_text(obj, source)) == var {
                found = true;
            }
        }
    });
    if found {
        return true;
    }
    each_node(node, "field_access", &mut |fa| {
        if let Some(obj) = fa.child_by_field_name("object") {
            if normalize_ws(node_text(obj, source)) == var {
                found = true;
            }
        }
    });
    found
}

const SPRING_AOP_ANNOTATIONS: &[&str] = &[
    "Transactional",
    "Async",
    "Cacheable",
    "CacheEvict",
    "CachePut",
];

fn private_spring_aop(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "method_declaration", &mut |method| {
        let Some(modifiers) = child_of_kind(method, "modifiers") else {
            return;
        };
        let bad_mod = ["private", "static", "final"]
            .into_iter()
            .find(|m| has_modifier(method, m));
        let Some(bad_mod) = bad_mod else {
            return;
        };
        let mut cursor = modifiers.walk();
        for child in modifiers.children(&mut cursor) {
            if !matches!(child.kind(), "marker_annotation" | "annotation") {
                continue;
            }
            let text = node_text(child, &ctx.source.text);
            let raw = text
                .trim_start_matches('@')
                .split(['(', ' '])
                .next()
                .unwrap_or("");
            let ann = simple_name(raw);
            if SPRING_AOP_ANNOTATIONS.contains(&ann) {
                ctx.report_with_fix(
                    "private-spring-aop",
                    method,
                    format!("@{ann} on a `{bad_mod}` method is silently ignored by Spring AOP proxies."),
                    Some(format!("Remove `{bad_mod}` (make the method public/non-final) or move @{ann} to a Spring bean method.")),
                    None,
                    out,
                );
                break;
            }
        }
    });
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
            let fix = if ctx.java_version.is_some_and(|v| v < 9) {
                "Declare `static final` and wrap with Collections.unmodifiableList()/unmodifiableSet()/unmodifiableMap()."
            } else {
                "Declare `static final` and initialize with List.of()/Set.of()/Map.of()."
            };
            ctx.report_with_fix(
                "mutable-static-field",
                field,
                "Static collection is mutable: make it final and unmodifiable (or immutable).",
                Some(fix.into()),
                None,
                out,
            );
        }
    });
}

fn java_version_feature(ctx: &CheckCtx, out: &mut Vec<Diagnostic>) {
    let Some(target) = ctx.java_version else {
        return;
    };

    // Java 9+: List.of / Set.of / Map.of / Map.ofEntries / Map.entry; Java 10+: *.copyOf
    if target < 10 {
        each_node(ctx.root, "method_invocation", &mut |node| {
            let Some(obj) = node.child_by_field_name("object") else {
                return;
            };
            let Some(name) = node.child_by_field_name("name") else {
                return;
            };
            let obj_name = simple_name(node_text(obj, &ctx.source.text).trim());
            let method = node_text(name, &ctx.source.text);
            let is_col = matches!(obj_name, "List" | "Set" | "Map");
            if !is_col {
                return;
            }
            if target < 9
                && (method == "of"
                    || (obj_name == "Map" && matches!(method, "ofEntries" | "entry")))
            {
                ctx.report_with_fix(
                    "java-version-feature",
                    node,
                    format!("{obj_name}.{method}() requires Java 9+, but project targets Java {target}."),
                    Some(format!(
                        "Use Java {target}-compatible collection initialization (e.g. Arrays.asList / Collections.unmodifiable*)."
                    )),
                    None,
                    out,
                );
            } else if method == "copyOf" {
                ctx.report_with_fix(
                    "java-version-feature",
                    node,
                    format!("{obj_name}.copyOf() requires Java 10+, but project targets Java {target}."),
                    Some(format!(
                        "Copy into a new collection and wrap with Collections.unmodifiable* for Java {target}."
                    )),
                    None,
                    out,
                );
            }
        });
    }

    // Java 9+: private interface methods
    if target < 9 {
        each_node(ctx.root, "interface_body", &mut |body| {
            let mut cursor = body.walk();
            for child in body.children(&mut cursor) {
                if child.kind() == "method_declaration" && has_modifier(child, "private") {
                    ctx.report_with_fix(
                        "java-version-feature",
                        child,
                        format!("Private interface methods require Java 9+, but project targets Java {target}."),
                        Some("Move the helper logic to a package-private utility class or static helper.".into()),
                        None,
                        out,
                    );
                }
            }
        });
    }

    // Java 10+: `var` local variable type inference
    if target < 10 {
        for kind in ["local_variable_declaration", "enhanced_for_statement"] {
            each_node(ctx.root, kind, &mut |node| {
                if let Some(ty) = node.child_by_field_name("type") {
                    if ty.kind() == "type_identifier" && node_text(ty, &ctx.source.text) == "var" {
                        ctx.report_with_fix(
                            "java-version-feature",
                            ty,
                            format!("`var` local variable inference requires Java 10+, but project targets Java {target}."),
                            Some("Replace `var` with the explicit Java type.".into()),
                            None,
                            out,
                        );
                    }
                }
            });
        }
    }

    // Java 14+: switch expressions and arrow switch rules (`case ... -> ...`)
    if target < 14 {
        each_node(ctx.root, "switch_expression", &mut |node| {
            let parent_is_stmt = node.parent().is_some_and(|p| {
                matches!(
                    p.kind(),
                    "block"
                        | "switch_block_statement_group"
                        | "if_statement"
                        | "for_statement"
                        | "enhanced_for_statement"
                        | "while_statement"
                        | "do_statement"
                        | "labeled_statement"
                )
            });
            let has_arrow = has_descendant_kind(node, "switch_rule");
            if !parent_is_stmt || has_arrow {
                ctx.report_with_fix(
                    "java-version-feature",
                    node,
                    format!("Switch expressions / arrow `case ->` require Java 14+, but project targets Java {target}."),
                    Some("Rewrite as a traditional `switch` statement with `case ...: ... break;`.".into()),
                    None,
                    out,
                );
            }
        });
    }

    // Java 15+: text blocks (`"""..."""`)
    if target < 15 {
        each_node(ctx.root, "string_literal", &mut |node| {
            if child_of_kind(node, "multiline_string_fragment").is_some()
                || node_text(node, &ctx.source.text).starts_with("\"\"\"")
            {
                ctx.report_with_fix(
                    "java-version-feature",
                    node,
                    format!("Text blocks (`\"\"\"`) require Java 15+, but project targets Java {target}."),
                    Some("Replace the text block with standard double-quoted string literals.".into()),
                    None,
                    out,
                );
            }
        });
    }

    // Java 16+: records and pattern matching for instanceof (`x instanceof String s`)
    if target < 16 {
        each_node(ctx.root, "record_declaration", &mut |node| {
            ctx.report_with_fix(
                "java-version-feature",
                node,
                format!(
                    "`record` declarations require Java 16+, but project targets Java {target}."
                ),
                Some(
                    "Rewrite as a standard `final class` with private final fields and getters."
                        .into(),
                ),
                None,
                out,
            );
        });
        each_node(ctx.root, "instanceof_expression", &mut |node| {
            if node.child_by_field_name("name").is_some() {
                ctx.report_with_fix(
                    "java-version-feature",
                    node,
                    format!("Pattern matching for `instanceof` requires Java 16+, but project targets Java {target}."),
                    Some("Check `x instanceof Type` first and cast explicitly inside the branch.".into()),
                    None,
                    out,
                );
            }
        });
    }

    // Java 17+: sealed classes / interfaces (`sealed`, `non-sealed`, `permits`)
    if target < 17 {
        for kind in ["class_declaration", "interface_declaration"] {
            each_node(ctx.root, kind, &mut |node| {
                if has_modifier(node, "sealed")
                    || has_modifier(node, "non-sealed")
                    || child_of_kind(node, "permits").is_some()
                {
                    ctx.report_with_fix(
                        "java-version-feature",
                        node,
                        format!("`sealed` / `permits` types require Java 17+, but project targets Java {target}."),
                        Some("Remove `sealed`/`non-sealed`/`permits` modifiers for Java {target} compatibility.".replace("{target}", &target.to_string())),
                        None,
                        out,
                    );
                }
            });
        }
    }
}

fn has_descendant_kind(node: Node<'_>, kind: &str) -> bool {
    let mut found = false;
    each_node(node, kind, &mut |_| found = true);
    found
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
