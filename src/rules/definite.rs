//! High-confidence runtime-correctness rules backed by static proofs:
//! discarded immutable BigDecimal results, non-terminating BigDecimal division,
//! zero divisors, int/long overflow, definite null unboxing, and lost causes.

use std::collections::HashSet;

use tree_sitter::Node;

use crate::diagnostic::Diagnostic;
use crate::source::{
    child_of_kind, invoked_name, node_annotations, node_modifiers, node_text, simple_name,
};

use super::{builtins, each_node, CheckCtx};

const BIGDECIMAL_IMMUTABLE_OPS: &[&str] = &[
    "add",
    "subtract",
    "multiply",
    "divide",
    "divideAndRemainder",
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

const WRAPPER_TYPES: &[&str] = &[
    "Integer",
    "Long",
    "Short",
    "Byte",
    "Character",
    "Float",
    "Double",
    "Boolean",
];

/// True when a Java decimal floating literal has an exact IEEE-754 binary
/// representation (e.g. `0.0`, `0.00`, `2.5`, `0.125`, `1000.0`), so
/// `new BigDecimal(literal)` cannot lose precision. Decimal fractions whose
/// reduced denominator contains a factor other than 2 (e.g. `0.1`, `0.01`)
/// are inexact.
pub(super) fn exact_floating_literal(raw: &str) -> bool {
    let s = raw.trim().replace('_', "");
    let is_float = s.ends_with(['f', 'F']);
    let s = s.trim_end_matches(['f', 'F', 'd', 'D']);
    let s = s
        .strip_prefix('-')
        .or_else(|| s.strip_prefix('+'))
        .unwrap_or(s);
    let (mantissa_part, exponent) = match s.find(['e', 'E']) {
        Some(idx) => {
            let Ok(exp) = s[idx + 1..].parse::<i32>() else {
                return false;
            };
            (&s[..idx], exp)
        }
        None => (s, 0),
    };
    let mut digits = String::new();
    let mut frac_digits: i32 = 0;
    let mut seen_dot = false;
    for ch in mantissa_part.chars() {
        if ch == '.' && !seen_dot {
            seen_dot = true;
        } else if ch.is_ascii_digit() {
            digits.push(ch);
            if seen_dot {
                frac_digits += 1;
            }
        } else {
            return false; // hex float literals etc. -> conservative
        }
    }
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        return true; // zero is always exact
    }
    let scale = frac_digits - exponent;
    if !(-64..=64).contains(&scale) {
        return false;
    }
    let mut m: u128 = 0;
    for ch in digits.chars() {
        let Some(next) = m
            .checked_mul(10)
            .and_then(|v| v.checked_add((ch as u8 - b'0') as u128))
        else {
            return false;
        };
        m = next;
    }
    // IEEE-754 binary32 has 24 significant bits; binary64 has 53.
    let precision_limit = if is_float { 1u128 << 24 } else { 1u128 << 53 };
    if scale <= 0 {
        let Some(scaled) = 10u128
            .checked_pow((-scale) as u32)
            .and_then(|p| m.checked_mul(p))
        else {
            return false;
        };
        return scaled <= precision_limit;
    }
    // value = m / 10^scale is dyadic iff 5^scale divides m; the quotient must
    // also fit in the IEEE significand.
    let mut q = m;
    for _ in 0..scale {
        if !q.is_multiple_of(5) {
            return false;
        }
        q /= 5;
    }
    q <= precision_limit
}

/// True when `node` is a local `double`/`float` variable initialized to an
/// exact floating literal and never reassigned before this use.
pub(super) fn exact_float_var(node: Node<'_>, ctx: &CheckCtx<'_>) -> bool {
    let text = &ctx.source.text;
    if node.kind() != "identifier" {
        return false;
    }
    if !ctx
        .symbols
        .type_of_at(node_text(node, text), node.start_byte())
        .is_some_and(|ty| matches!(simple_name(ty), "double" | "float"))
    {
        return false;
    }
    let Some(decl) = declaration_for(ctx, node_text(node, text), node) else {
        return false;
    };
    let Some(init) = decl.child_by_field_name("value") else {
        return false;
    };
    let mut lit = unwrap_parens(init);
    if lit.kind() == "unary_expression" {
        let Some(value) = lit.child_by_field_name("value") else {
            return false;
        };
        lit = unwrap_parens(value);
    }
    if lit.kind() != "decimal_floating_point_literal"
        || !exact_floating_literal(node_text(lit, text))
    {
        return false;
    }
    let Some(container) = nearest_container(node) else {
        return false;
    };
    let var_name = node_text(node, text);
    let mut reassigned = false;
    each_node(container, "assignment_expression", &mut |assign| {
        if assign.start_byte() < node.start_byte()
            && assign
                .child_by_field_name("left")
                .is_some_and(|left| node_text(left, text) == var_name)
        {
            reassigned = true;
        }
    });
    each_node(container, "update_expression", &mut |upd| {
        if upd.start_byte() < node.start_byte()
            && upd
                .named_child(0)
                .is_some_and(|target| node_text(target, text) == var_name)
        {
            reassigned = true;
        }
    });
    !reassigned
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NumericKind {
    Int,
    Long,
    Floating,
    Unknown,
}

fn named_args<'tree>(call: Node<'tree>) -> Vec<Node<'tree>> {
    let Some(args) = child_of_kind(call, "argument_list") else {
        return Vec::new();
    };
    let mut cursor = args.walk();
    args.children(&mut cursor)
        .filter(|c| c.is_named() && !c.kind().contains("comment"))
        .collect()
}

fn is_bigdecimal(node: Node<'_>, ctx: &CheckCtx<'_>) -> bool {
    builtins::expr_type_at(node, ctx)
        .as_deref()
        .is_some_and(|ty| simple_name(ty) == "BigDecimal")
}

fn unwrap_parens<'tree>(mut node: Node<'tree>) -> Node<'tree> {
    while node.kind() == "parenthesized_expression" {
        let mut cursor = node.walk();
        let Some(inner) = node.children(&mut cursor).find(|c| c.is_named()) else {
            break;
        };
        node = inner;
    }
    node
}

fn numeric_kind_of_type(raw: &str) -> NumericKind {
    match simple_name(raw.trim()) {
        "int" | "Integer" | "short" | "Short" | "byte" | "Byte" | "char" | "Character" => {
            NumericKind::Int
        }
        "long" | "Long" => NumericKind::Long,
        "float" | "Float" | "double" | "Double" => NumericKind::Floating,
        _ => NumericKind::Unknown,
    }
}

fn numeric_kind(node: Node<'_>, ctx: &CheckCtx<'_>) -> NumericKind {
    let text = &ctx.source.text;
    match node.kind() {
        "decimal_integer_literal"
        | "hex_integer_literal"
        | "octal_integer_literal"
        | "binary_integer_literal" => {
            if node_text(node, text).ends_with(['l', 'L']) {
                NumericKind::Long
            } else {
                NumericKind::Int
            }
        }
        "decimal_floating_point_literal" | "hex_floating_point_literal" => NumericKind::Floating,
        "cast_expression" => node
            .child_by_field_name("type")
            .map(|ty| numeric_kind_of_type(node_text(ty, text)))
            .unwrap_or(NumericKind::Unknown),
        "parenthesized_expression" => {
            let mut cursor = node.walk();
            let inner = node
                .children(&mut cursor)
                .find(|c| c.is_named())
                .map(|inner| numeric_kind(inner, ctx))
                .unwrap_or(NumericKind::Unknown);
            inner
        }
        "unary_expression" => {
            let op = node
                .child_by_field_name("operator")
                .map(|o| node_text(o, text));
            if op == Some("!") {
                NumericKind::Unknown
            } else {
                node.child_by_field_name("value")
                    .map(|v| numeric_kind(v, ctx))
                    .unwrap_or(NumericKind::Unknown)
            }
        }
        "update_expression" => node
            .child_by_field_name("value")
            .or_else(|| node.named_child(0))
            .map(|v| numeric_kind(v, ctx))
            .unwrap_or(NumericKind::Unknown),
        "binary_expression" => {
            let op = node
                .child_by_field_name("operator")
                .map(|o| node_text(o, text));
            if !matches!(
                op,
                Some("+" | "-" | "*" | "/" | "%" | "<<" | ">>" | ">>>" | "&" | "|" | "^")
            ) {
                return NumericKind::Unknown;
            }
            let left = node
                .child_by_field_name("left")
                .map(|n| numeric_kind(n, ctx))
                .unwrap_or(NumericKind::Unknown);
            let right = node
                .child_by_field_name("right")
                .map(|n| numeric_kind(n, ctx))
                .unwrap_or(NumericKind::Unknown);
            if left == NumericKind::Floating || right == NumericKind::Floating {
                NumericKind::Floating
            } else if left == NumericKind::Long || right == NumericKind::Long {
                NumericKind::Long
            } else if left == NumericKind::Int && right == NumericKind::Int {
                NumericKind::Int
            } else {
                NumericKind::Unknown
            }
        }
        _ => builtins::expr_type_at(node, ctx)
            .as_deref()
            .map(numeric_kind_of_type)
            .unwrap_or(NumericKind::Unknown),
    }
}

fn parse_integer_literal(raw: &str) -> Option<(i128, NumericKind)> {
    let mut s = raw.trim().replace('_', "");
    let is_long = s.ends_with(['l', 'L']);
    if is_long {
        s.pop();
    }
    let kind = if is_long {
        NumericKind::Long
    } else {
        NumericKind::Int
    };
    let (radix, digits) = if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))
    {
        (16, rest)
    } else if let Some(rest) = s.strip_prefix("0b").or_else(|| s.strip_prefix("0B")) {
        (2, rest)
    } else if s.len() > 1 && s.starts_with('0') {
        (8, &s[1..])
    } else {
        (10, s.as_str())
    };
    if digits.is_empty() {
        return None;
    }
    let value = i128::from_str_radix(digits, radix).ok()?;
    // Java long hex/octal literals can represent unsigned 64-bit bit patterns.
    if is_long && value <= u64::MAX as i128 {
        return Some(((value as u64 as i64) as i128, kind));
    }
    if is_long && value > i64::MAX as i128 {
        return None;
    }
    Some((value, kind))
}

/// Parse an exact decimal literal into `(mantissa, scale)` representing `mantissa * 10^-scale`.
fn parse_decimal(raw: &str) -> Option<(i128, i32)> {
    let s = raw.trim();
    let (negative, s) = if let Some(rest) = s.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = s.strip_prefix('+') {
        (false, rest)
    } else {
        (false, s)
    };
    let (mantissa_part, exponent) = match s.find(['e', 'E']) {
        Some(idx) => (&s[..idx], s[idx + 1..].parse::<i32>().ok()?),
        None => (s, 0),
    };
    if !(-30..=30).contains(&exponent) {
        return None;
    }
    let mut digits = String::new();
    let mut frac_digits: i32 = 0;
    let mut seen_dot = false;
    for ch in mantissa_part.chars() {
        if ch == '.' && !seen_dot {
            seen_dot = true;
        } else if ch.is_ascii_digit() {
            digits.push(ch);
            if seen_dot {
                frac_digits += 1;
            }
        } else {
            return None;
        }
    }
    if digits.is_empty() || digits.len() > 35 {
        return None;
    }
    let scale = frac_digits - exponent;
    if !(-30..=30).contains(&scale) {
        return None;
    }
    let mut mantissa: i128 = 0;
    for ch in digits.chars() {
        mantissa = mantissa
            .checked_mul(10)?
            .checked_add((ch as u8 - b'0') as i128)?;
    }
    if negative {
        mantissa = -mantissa;
    }
    Some((mantissa, scale))
}

/// Exact constant value of a BigDecimal expression: `(mantissa, scale)`.
fn bigdecimal_const(node: Node<'_>, ctx: &CheckCtx<'_>) -> Option<(i128, i32)> {
    let text = &ctx.source.text;
    match node.kind() {
        "parenthesized_expression" => {
            let mut cursor = node.walk();
            let inner = node.children(&mut cursor).find(|c| c.is_named())?;
            bigdecimal_const(inner, ctx)
        }
        "string_literal" => {
            let raw = node_text(node, text);
            let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
            parse_decimal(inner)
        }
        "field_access" => {
            let obj = node.child_by_field_name("object")?;
            let field = node.child_by_field_name("field")?;
            if simple_name(node_text(obj, text)) != "BigDecimal" {
                return None;
            }
            match node_text(field, text) {
                "ZERO" => Some((0, 0)),
                "ONE" => Some((1, 0)),
                "TEN" => Some((10, 0)),
                _ => None,
            }
        }
        "object_creation_expression" => {
            let ty = node.child_by_field_name("type")?;
            if simple_name(node_text(ty, text)) != "BigDecimal" {
                return None;
            }
            let args = named_args(node);
            if args.len() != 1 {
                return None;
            }
            match args[0].kind() {
                "string_literal" => bigdecimal_const(args[0], ctx),
                "decimal_integer_literal" | "unary_expression" => {
                    let (v, _) = const_int_value(args[0], ctx)?;
                    Some((v, 0))
                }
                _ => None,
            }
        }
        "method_invocation" => {
            if invoked_name(node, text) != Some("valueOf") {
                return None;
            }
            let obj = node.child_by_field_name("object")?;
            if simple_name(node_text(obj, text)) != "BigDecimal" {
                return None;
            }
            let args = named_args(node);
            if args.len() != 1 {
                return None;
            }
            let arg = unwrap_parens(args[0]);
            match arg.kind() {
                "decimal_integer_literal" | "decimal_floating_point_literal" => {
                    parse_decimal(node_text(arg, text))
                }
                "unary_expression" => {
                    let op = arg.child_by_field_name("operator")?;
                    if node_text(op, text) != "-" {
                        return None;
                    }
                    let val = arg.child_by_field_name("value")?;
                    if !matches!(
                        val.kind(),
                        "decimal_integer_literal" | "decimal_floating_point_literal"
                    ) {
                        return None;
                    }
                    parse_decimal(node_text(val, text)).map(|(m, s)| (-m, s))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Returns `Some(true)` only when `a / b` mathematically has a non-terminating
/// decimal expansion, i.e. the reduced denominator contains a prime other than 2 or 5.
fn non_terminating_quotient(a: (i128, i32), b: (i128, i32)) -> Option<bool> {
    if b.0 == 0 {
        return None;
    }
    let g = gcd_i128(a.0.unsigned_abs(), b.0.unsigned_abs()) as i128;
    let mut denom = b.0.abs() / g;
    while denom % 2 == 0 {
        denom /= 2;
    }
    while denom % 5 == 0 {
        denom /= 5;
    }
    Some(denom != 1)
}

fn gcd_i128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn nearest_container<'tree>(node: Node<'tree>) -> Option<Node<'tree>> {
    let mut cur = node.parent();
    while let Some(n) = cur {
        if matches!(
            n.kind(),
            "method_declaration"
                | "constructor_declaration"
                | "compact_constructor_declaration"
                | "lambda_expression"
                | "static_initializer"
                | "class_body"
                | "interface_body"
                | "enum_body"
        ) {
            return Some(n);
        }
        cur = n.parent();
    }
    None
}

fn const_int_value(node: Node<'_>, ctx: &CheckCtx<'_>) -> Option<(i128, NumericKind)> {
    const_int_value_depth(node, ctx, 0)
}

fn const_int_value_depth(
    node: Node<'_>,
    ctx: &CheckCtx<'_>,
    depth: usize,
) -> Option<(i128, NumericKind)> {
    if depth > 16 {
        return None;
    }
    let text = &ctx.source.text;
    match node.kind() {
        "decimal_integer_literal"
        | "hex_integer_literal"
        | "octal_integer_literal"
        | "binary_integer_literal" => parse_integer_literal(node_text(node, text)),
        "parenthesized_expression" => {
            let mut cursor = node.walk();
            let inner = node.children(&mut cursor).find(|c| c.is_named())?;
            const_int_value_depth(inner, ctx, depth + 1)
        }
        "cast_expression" => {
            let ty = node.child_by_field_name("type")?;
            let kind = numeric_kind_of_type(node_text(ty, text));
            if !matches!(kind, NumericKind::Int | NumericKind::Long) {
                return None;
            }
            let value = node.child_by_field_name("value")?;
            let (v, _) = const_int_value_depth(value, ctx, depth + 1)?;
            Some((v, kind))
        }
        "unary_expression" => {
            let op = node_text(node.child_by_field_name("operator")?, text);
            let value = node.child_by_field_name("value")?;
            let (v, kind) = const_int_value_depth(value, ctx, depth + 1)?;
            match op {
                "-" => Some((-v, kind)),
                "+" => Some((v, kind)),
                "~" => Some((!v, kind)),
                _ => None,
            }
        }
        "binary_expression" => {
            let op = node_text(node.child_by_field_name("operator")?, text);
            let (l, lk) = const_int_value_depth(node.child_by_field_name("left")?, ctx, depth + 1)?;
            let (r, rk) =
                const_int_value_depth(node.child_by_field_name("right")?, ctx, depth + 1)?;
            let kind = if lk == NumericKind::Long || rk == NumericKind::Long {
                NumericKind::Long
            } else {
                NumericKind::Int
            };
            let result = match op {
                "+" => l.checked_add(r),
                "-" => l.checked_sub(r),
                "*" => l.checked_mul(r),
                "/" => (r != 0).then(|| l.checked_div(r)).flatten(),
                "%" => (r != 0).then(|| l.checked_rem(r)).flatten(),
                "&" => Some(l & r),
                "|" => Some(l | r),
                "^" => Some(l ^ r),
                // Java masks shift counts; skip rather than risk a false proof.
                _ => None,
            };
            result.map(|v| (v, kind))
        }
        "field_access" => constant_field_value(node, ctx),
        "identifier" => local_const_value(node, ctx, depth),
        _ => None,
    }
}

fn constant_field_value(node: Node<'_>, ctx: &CheckCtx<'_>) -> Option<(i128, NumericKind)> {
    let text = &ctx.source.text;
    let obj = node.child_by_field_name("object")?;
    let field = node.child_by_field_name("field")?;
    match (simple_name(node_text(obj, text)), node_text(field, text)) {
        ("Integer", "MAX_VALUE") => Some((i32::MAX as i128, NumericKind::Int)),
        ("Integer", "MIN_VALUE") => Some((i32::MIN as i128, NumericKind::Int)),
        ("Short", "MAX_VALUE") => Some((i16::MAX as i128, NumericKind::Int)),
        ("Short", "MIN_VALUE") => Some((i16::MIN as i128, NumericKind::Int)),
        ("Byte", "MAX_VALUE") => Some((i8::MAX as i128, NumericKind::Int)),
        ("Byte", "MIN_VALUE") => Some((i8::MIN as i128, NumericKind::Int)),
        ("Character", "MAX_VALUE") => Some((u16::MAX as i128, NumericKind::Int)),
        ("Character", "MIN_VALUE") => Some((0, NumericKind::Int)),
        ("Long", "MAX_VALUE") => Some((i64::MAX as i128, NumericKind::Long)),
        ("Long", "MIN_VALUE") => Some((i64::MIN as i128, NumericKind::Long)),
        _ => None,
    }
}

/// Resolve an identifier whose value is provably a constant int/long literal
/// within the same container and is never reassigned.
fn local_const_value(
    node: Node<'_>,
    ctx: &CheckCtx<'_>,
    depth: usize,
) -> Option<(i128, NumericKind)> {
    let text = &ctx.source.text;
    let name = node_text(node, text);
    let declared_kind = ctx
        .symbols
        .type_of_at(name, node.start_byte())
        .map(numeric_kind_of_type)?;
    if !matches!(declared_kind, NumericKind::Int | NumericKind::Long) {
        return None;
    }
    let use_container = nearest_container(node);
    let mut best: Option<(Node<'_>, usize)> = None;
    each_node(ctx.root, "variable_declarator", &mut |decl| {
        if decl.start_byte() >= node.start_byte() {
            return;
        }
        let Some(name_node) = decl.child_by_field_name("name") else {
            return;
        };
        if node_text(name_node, text) != name {
            return;
        }
        if nearest_container(decl) != use_container {
            return;
        }
        if best.is_none_or(|(b, _)| decl.start_byte() > b.start_byte()) {
            best = Some((decl, decl.start_byte()));
        }
    });
    // Also allow `final` fields with constant initializers.
    each_node(ctx.root, "field_declaration", &mut |field| {
        if field.start_byte() >= node.start_byte() {
            return;
        }
        if !node_modifiers(field, text).contains(&"final") {
            return;
        }
        let mut cursor = field.walk();
        for child in field.children(&mut cursor) {
            if child.kind() != "variable_declarator" {
                continue;
            }
            let Some(name_node) = child.child_by_field_name("name") else {
                continue;
            };
            if node_text(name_node, text) == name
                && best.is_none_or(|(_, start)| child.start_byte() > start)
            {
                best = Some((child, child.start_byte()));
            }
        }
    });
    let (decl, _) = best?;
    let is_field = decl
        .parent()
        .is_some_and(|p| p.kind() == "field_declaration");
    let container = if is_field { ctx.root } else { use_container? };
    // Any reassignment or increment invalidates the constant proof.
    let mut reassigned = false;
    each_node(container, "assignment_expression", &mut |assign| {
        if assign.start_byte() >= node.start_byte() {
            return;
        }
        let Some(left) = assign.child_by_field_name("left") else {
            return;
        };
        if node_text(left, text) == name {
            reassigned = true;
        }
    });
    each_node(container, "update_expression", &mut |upd| {
        if upd.start_byte() >= node.start_byte() {
            return;
        }
        if upd
            .named_child(0)
            .is_some_and(|c| node_text(c, text) == name)
        {
            reassigned = true;
        }
    });
    if reassigned {
        return None;
    }
    let init = decl.child_by_field_name("value")?;
    let (value, _) = const_int_value_depth(init, ctx, depth + 1)?;
    Some((value, declared_kind))
}

fn out_of_range(value: i128, kind: NumericKind) -> bool {
    match kind {
        NumericKind::Int => value < i32::MIN as i128 || value > i32::MAX as i128,
        NumericKind::Long => value < i64::MIN as i128 || value > i64::MAX as i128,
        _ => false,
    }
}

fn arithmetic_result(op: &str, left: i128, right: i128) -> Option<i128> {
    match op {
        "+=" | "+" => left.checked_add(right),
        "-=" | "-" => left.checked_sub(right),
        "*=" | "*" => left.checked_mul(right),
        "/=" | "/" => (right != 0).then(|| left.checked_div(right)).flatten(),
        _ => None,
    }
}

/// 1. Discarded result of an immutable BigDecimal operation.
pub fn bigdecimal_ignored_result(ctx: &CheckCtx<'_>, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "expression_statement", &mut |stmt| {
        let mut cursor = stmt.walk();
        let Some(call) = stmt
            .children(&mut cursor)
            .find(|c| c.is_named() && !c.kind().contains("comment"))
        else {
            return;
        };
        if call.kind() != "method_invocation" {
            return;
        }
        let Some(name) = invoked_name(call, &ctx.source.text) else {
            return;
        };
        if !BIGDECIMAL_IMMUTABLE_OPS.contains(&name) {
            return;
        }
        let Some(obj) = call.child_by_field_name("object") else {
            return;
        };
        if !is_bigdecimal(obj, ctx) {
            return;
        }
        ctx.report_with_fix(
            "bigdecimal-ignored-result",
            call,
            format!(
                "BigDecimal is immutable; the result of `{name}(...)` is discarded and `{}` is unchanged.",
                node_text(obj, &ctx.source.text)
            ),
            Some(
                "Assign the returned BigDecimal to a variable (e.g. `x = x.add(...)`); the receiver itself never changes."
                    .into(),
            ),
            None,
            out,
        );
    });
}

/// 2. Exact BigDecimal.divide() on constants that cannot terminate without rounding.
pub fn bigdecimal_divide_without_rounding(ctx: &CheckCtx<'_>, out: &mut Vec<Diagnostic>) {
    each_node(ctx.root, "method_invocation", &mut |node| {
        let text = &ctx.source.text;
        if invoked_name(node, text) != Some("divide") {
            return;
        }
        let Some(obj) = node.child_by_field_name("object") else {
            return;
        };
        if !is_bigdecimal(obj, ctx) {
            return;
        }
        let args = named_args(node);
        if args.is_empty() {
            return;
        }
        let rounding_specified = match args.len() {
            1 => false,
            2 => {
                let second = args[1];
                let arg_text = node_text(second, text);
                let known_rounding = arg_text.contains("RoundingMode.")
                    || arg_text.contains("MathContext.")
                    || builtins::expr_type_at(second, ctx)
                        .as_deref()
                        .is_some_and(|ty| {
                            ty.contains("RoundingMode") || ty.contains("MathContext")
                        });
                if known_rounding {
                    true
                } else if second.kind() == "decimal_integer_literal" {
                    // Java 9+: divide(BigDecimal, int scale) still requires an exact result;
                    // Java <= 8: deprecated divide(BigDecimal, int roundingMode).
                    !ctx.java_version.is_some_and(|v| v >= 9)
                } else {
                    true
                }
            }
            _ => true,
        };
        if rounding_specified {
            return;
        }
        let (Some(a), Some(b)) = (bigdecimal_const(obj, ctx), bigdecimal_const(args[0], ctx))
        else {
            return;
        };
        if b.0 == 0 {
            return; // covered by division-by-zero
        }
        if non_terminating_quotient(a, b) == Some(true) {
            ctx.report_with_fix(
                "bigdecimal-divide-without-rounding",
                node,
                format!(
                    "`{}.divide({})` has a non-terminating decimal expansion and no rounding mode (ArithmeticException).",
                    node_text(obj, text),
                    node_text(args[0], text)
                ),
                Some("Specify a RoundingMode or MathContext, e.g. `divide(b, 2, RoundingMode.HALF_UP)`.".into()),
                None,
                out,
            );
        }
    });
}

/// 3. Statically proven division by constant zero (integer / and %, BigDecimal.divide).
pub fn division_by_zero(ctx: &CheckCtx<'_>, out: &mut Vec<Diagnostic>) {
    let text = &ctx.source.text;
    each_node(ctx.root, "binary_expression", &mut |node| {
        let Some(op) = node.child_by_field_name("operator") else {
            return;
        };
        if !matches!(node_text(op, text), "/" | "%") {
            return;
        }
        if numeric_kind(node, ctx) == NumericKind::Floating {
            return;
        }
        let Some(right) = node.child_by_field_name("right") else {
            return;
        };
        if numeric_kind(right, ctx) == NumericKind::Floating {
            return;
        }
        if const_int_value(right, ctx).is_some_and(|(v, _)| v == 0) {
            ctx.report_with_fix(
                "division-by-zero",
                node,
                format!(
                    "Integer `{}` has a statically proven zero divisor (ArithmeticException).",
                    normalize_ws(node_text(node, text))
                ),
                Some("Ensure the divisor is non-zero before dividing.".into()),
                None,
                out,
            );
        }
    });
    each_node(ctx.root, "method_invocation", &mut |node| {
        if invoked_name(node, text) != Some("divide") {
            return;
        }
        let Some(obj) = node.child_by_field_name("object") else {
            return;
        };
        if !is_bigdecimal(obj, ctx) {
            return;
        }
        let args = named_args(node);
        if args.is_empty() {
            return;
        }
        if bigdecimal_const(args[0], ctx).is_some_and(|(m, _)| m == 0) {
            ctx.report_with_fix(
                "division-by-zero",
                node,
                format!(
                    "`BigDecimal.divide({})` divides by a statically proven zero (ArithmeticException).",
                    node_text(args[0], text)
                ),
                Some("Ensure the divisor is non-zero before dividing.".into()),
                None,
                out,
            );
        }
    });
}

/// 4. Statically proven int/long overflow (silent wrap-around in Java).
pub fn integer_overflow(ctx: &CheckCtx<'_>, out: &mut Vec<Diagnostic>) {
    let text = &ctx.source.text;
    each_node(ctx.root, "binary_expression", &mut |node| {
        let Some(op) = node.child_by_field_name("operator") else {
            return;
        };
        let op = node_text(op, text);
        let kind = numeric_kind(node, ctx);
        if !matches!(kind, NumericKind::Int | NumericKind::Long) {
            return;
        }
        let (Some((left, _)), Some((right, _))) = (
            node.child_by_field_name("left")
                .and_then(|n| const_int_value(n, ctx)),
            node.child_by_field_name("right")
                .and_then(|n| const_int_value(n, ctx)),
        ) else {
            return;
        };
        let Some(result) = arithmetic_result(op, left, right) else {
            return;
        };
        if out_of_range(result, kind) {
            let name = if kind == NumericKind::Long {
                "long"
            } else {
                "int"
            };
            ctx.report_with_fix(
                "integer-overflow",
                node,
                format!(
                    "Statically proven `{name}` overflow in `{}` (result {result} wraps around).",
                    normalize_ws(node_text(node, text))
                ),
                Some("Use Math.*Exact(...) or widen to a larger type (long/BigInteger) before the operation.".into()),
                None,
                out,
            );
        }
    });
    each_node(ctx.root, "assignment_expression", &mut |node| {
        let mut cursor = node.walk();
        let Some(op) = node.children(&mut cursor).find_map(|c| {
            let token = node_text(c, text);
            matches!(token, "+=" | "-=" | "*=" | "/=").then_some(token)
        }) else {
            return;
        };
        let Some(left) = node.child_by_field_name("left") else {
            return;
        };
        let kind = numeric_kind(left, ctx);
        if !matches!(kind, NumericKind::Int | NumericKind::Long) {
            return;
        }
        let (Some((l, _)), Some((r, _))) = (
            const_int_value(left, ctx),
            node.child_by_field_name("right")
                .and_then(|n| const_int_value(n, ctx)),
        ) else {
            return;
        };
        let Some(result) = arithmetic_result(op, l, r) else {
            return;
        };
        if out_of_range(result, kind) {
            let name = if kind == NumericKind::Long {
                "long"
            } else {
                "int"
            };
            ctx.report_with_fix(
                "integer-overflow",
                node,
                format!(
                    "Statically proven `{name}` overflow in `{}` (result {result} wraps around).",
                    normalize_ws(node_text(node, text))
                ),
                Some("Use Math.*Exact(...) or widen to a larger type before the operation.".into()),
                None,
                out,
            );
        }
    });
    each_node(ctx.root, "update_expression", &mut |node| {
        let mut cursor = node.walk();
        let delta = node
            .children(&mut cursor)
            .find_map(|c| match node_text(c, text) {
                "++" => Some(1),
                "--" => Some(-1),
                _ => None,
            });
        let Some(delta) = delta else {
            return;
        };
        let Some(target) = node.named_child(0) else {
            return;
        };
        let kind = numeric_kind(target, ctx);
        if !matches!(kind, NumericKind::Int | NumericKind::Long) {
            return;
        }
        let Some((value, _)) = const_int_value(target, ctx) else {
            return;
        };
        let result = value + delta;
        if out_of_range(result, kind) {
            let name = if kind == NumericKind::Long {
                "long"
            } else {
                "int"
            };
            ctx.report_with_fix(
                "integer-overflow",
                node,
                format!(
                    "Statically proven `{name}` overflow in `{}` (result {result} wraps around).",
                    normalize_ws(node_text(node, text))
                ),
                Some("Guard against the boundary or widen to a larger type.".into()),
                None,
                out,
            );
        }
    });
}

fn is_wrapper(ty: &str) -> bool {
    WRAPPER_TYPES.contains(&simple_name(ty))
}

fn declaration_name<'text>(node: Node<'_>, text: &'text str) -> Option<&'text str> {
    if let Some(name) = node.child_by_field_name("name") {
        if name.kind() == "identifier" {
            return Some(node_text(name, text));
        }
    }
    let mut cursor = node.walk();
    let found = node
        .children(&mut cursor)
        .find(|c| c.kind() == "identifier")
        .map(|c| node_text(c, text));
    found
}

/// Find the declaration of `name` visible at `use_node`, preferring the innermost one.
fn declaration_for<'tree>(
    ctx: &CheckCtx<'tree>,
    name: &str,
    use_node: Node<'tree>,
) -> Option<Node<'tree>> {
    let text = &ctx.source.text;
    let use_container = nearest_container(use_node);
    let mut best: Option<(Node<'tree>, usize)> = None;
    for kind in [
        "variable_declarator",
        "formal_parameter",
        "catch_formal_parameter",
        "resource",
        "field_declaration",
    ] {
        each_node(ctx.root, kind, &mut |decl| {
            if decl.start_byte() > use_node.start_byte() {
                return;
            }
            if declaration_name(decl, text) != Some(name) {
                return;
            }
            let is_field = kind == "field_declaration";
            if !is_field && nearest_container(decl) != use_container {
                return;
            }
            if best.is_none_or(|(_, start)| decl.start_byte() >= start) {
                best = Some((decl, decl.start_byte()));
            }
        });
    }
    best.map(|(node, _)| node)
}

fn is_nullable_declaration(decl: Node<'_>, ctx: &CheckCtx<'_>) -> bool {
    let text = &ctx.source.text;
    // `@Nullable` on the declaration itself or on its parent local/field declaration.
    let annotated = [Some(decl), decl.parent()]
        .into_iter()
        .flatten()
        .any(|n| node_annotations(n, text).contains(&"Nullable"));
    if annotated {
        return true;
    }
    // Explicit `= null` initializer.
    let init = decl.child_by_field_name("value").or_else(|| {
        decl.parent().and_then(|p| {
            if p.kind() == "field_declaration" {
                p.child_by_field_name("value")
            } else {
                None
            }
        })
    });
    init.is_some_and(|v| unwrap_parens(v).kind() == "null_literal")
}

/// True only when `name` is proven to be null or `@Nullable` at `use_node` with no
/// intervening non-null assignment or null guard in the same container.
fn nullable_wrapper_at(name: &str, use_node: Node<'_>, ctx: &CheckCtx<'_>) -> bool {
    let text = &ctx.source.text;
    let Some(ty) = ctx.symbols.type_of_at(name, use_node.start_byte()) else {
        return false;
    };
    if !is_wrapper(ty) {
        return false;
    }
    let Some(decl) = declaration_for(ctx, name, use_node) else {
        return false;
    };
    if !is_nullable_declaration(decl, ctx) {
        return false;
    }
    let container = if decl.kind() == "field_declaration"
        || decl
            .parent()
            .is_some_and(|p| p.kind() == "field_declaration")
    {
        ctx.root
    } else {
        let Some(c) = nearest_container(use_node) else {
            return false;
        };
        c
    };
    let mut guarded_or_reassigned = false;
    each_node(container, "assignment_expression", &mut |assign| {
        if assign.start_byte() >= use_node.start_byte() {
            return;
        }
        if let Some(left) = assign.child_by_field_name("left") {
            if node_text(left, text) == name {
                guarded_or_reassigned = true;
            }
        }
    });
    each_node(container, "binary_expression", &mut |bin| {
        if bin.start_byte() >= use_node.start_byte() {
            return;
        }
        let Some(op) = bin.child_by_field_name("operator") else {
            return;
        };
        if !matches!(node_text(op, text), "==" | "!=") {
            return;
        }
        let left = bin.child_by_field_name("left");
        let right = bin.child_by_field_name("right");
        let mentions_name_and_null = [left, right]
            .into_iter()
            .flatten()
            .any(|n| node_text(n, text) == name)
            && [left, right]
                .into_iter()
                .flatten()
                .any(|n| n.kind() == "null_literal");
        if mentions_name_and_null {
            guarded_or_reassigned = true;
        }
    });
    each_node(container, "method_invocation", &mut |call| {
        if call.start_byte() >= use_node.start_byte() {
            return;
        }
        let Some(obj) = call.child_by_field_name("object") else {
            return;
        };
        if node_text(obj, text) != "Objects" {
            return;
        }
        if matches!(invoked_name(call, text), Some("nonNull" | "isNull"))
            && named_args(call).iter().any(|a| node_text(*a, text) == name)
        {
            guarded_or_reassigned = true;
        }
    });
    !guarded_or_reassigned
}

fn report_unbox(node: Node<'_>, ctx: &CheckCtx<'_>, out: &mut Vec<Diagnostic>) {
    let node = unwrap_parens(node);
    if node.kind() != "identifier" {
        return;
    }
    let name = node_text(node, &ctx.source.text);
    if !nullable_wrapper_at(name, node, ctx) {
        return;
    }
    ctx.report_with_fix(
        "nullable-unboxing",
        node,
        format!("`{name}` is null or @Nullable and is unboxed here (NullPointerException)."),
        Some("Check for null before unboxing, or use a primitive / Optional.".into()),
        None,
        out,
    );
}

/// 5. Unboxing a wrapper statically proven to be null or @Nullable.
pub fn nullable_unboxing(ctx: &CheckCtx<'_>, out: &mut Vec<Diagnostic>) {
    let text = &ctx.source.text;
    let mut reported: HashSet<usize> = HashSet::new();
    let mut check = |node: Node<'_>| {
        let n = unwrap_parens(node);
        if reported.insert(n.start_byte()) {
            report_unbox(n, ctx, out);
        }
    };
    each_node(ctx.root, "binary_expression", &mut |bin| {
        let Some(op) = bin.child_by_field_name("operator") else {
            return;
        };
        let op = node_text(op, text);
        if !matches!(
            op,
            "+" | "-"
                | "*"
                | "/"
                | "%"
                | "<<"
                | ">>"
                | ">>>"
                | "&"
                | "|"
                | "^"
                | "<"
                | "<="
                | ">"
                | ">="
        ) {
            return;
        }
        let (Some(left), Some(right)) = (
            bin.child_by_field_name("left"),
            bin.child_by_field_name("right"),
        ) else {
            return;
        };
        // String concatenation does not unbox.
        if op == "+" && (left.kind() == "string_literal" || right.kind() == "string_literal") {
            return;
        }
        check(left);
        check(right);
    });
    each_node(ctx.root, "unary_expression", &mut |un| {
        let Some(op) = un.child_by_field_name("operator") else {
            return;
        };
        if matches!(node_text(op, text), "+" | "-" | "~") {
            if let Some(value) = un.child_by_field_name("value") {
                check(value);
            }
        }
    });
    each_node(ctx.root, "update_expression", &mut |upd| {
        if let Some(target) = upd.named_child(0) {
            check(target);
        }
    });
    each_node(ctx.root, "assignment_expression", &mut |assign| {
        let mut cursor = assign.walk();
        let is_compound = assign.children(&mut cursor).any(|c| {
            matches!(
                node_text(c, text),
                "+=" | "-=" | "*=" | "/=" | "%=" | "<<=" | ">>=" | "&=" | "|=" | "^="
            )
        });
        if is_compound {
            if let Some(left) = assign.child_by_field_name("left") {
                check(left);
            }
        }
    });
    each_node(ctx.root, "variable_declarator", &mut |decl| {
        let Some(parent) = decl.parent() else {
            return;
        };
        if parent.kind() != "local_variable_declaration" {
            return;
        }
        let Some(ty) = parent.child_by_field_name("type") else {
            return;
        };
        let raw = node_text(ty, text);
        if raw == "var" {
            return;
        }
        if numeric_kind_of_type(raw) != NumericKind::Unknown || raw.trim() == "boolean" {
            if let Some(value) = decl.child_by_field_name("value") {
                check(value);
            }
        }
    });
    each_node(ctx.root, "return_statement", &mut |ret| {
        let Some(expr) = ret.named_child(0) else {
            return;
        };
        if expr.kind().contains("comment") {
            return;
        }
        let mut cur = ret.parent();
        while let Some(anc) = cur {
            if anc.kind() == "method_declaration" {
                if let Some(ty) = anc.child_by_field_name("type") {
                    let raw = node_text(ty, text);
                    if numeric_kind_of_type(raw) != NumericKind::Unknown || raw.trim() == "boolean"
                    {
                        check(expr);
                    }
                }
                break;
            }
            if matches!(anc.kind(), "lambda_expression" | "constructor_declaration") {
                break;
            }
            cur = anc.parent();
        }
    });
}

fn normalize_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn thrown_exception<'tree>(throw_node: Node<'tree>, ctx: &CheckCtx<'_>) -> Option<Node<'tree>> {
    let text = &ctx.source.text;
    let mut cursor = throw_node.walk();
    let created = throw_node
        .children(&mut cursor)
        .find(|c| c.kind() == "object_creation_expression")?;
    let ty = created.child_by_field_name("type")?;
    let type_name = simple_name(node_text(ty, text).trim());
    (type_name.ends_with("Exception") || type_name.ends_with("Error") || type_name == "Throwable")
        .then_some(created)
}

fn is_throwable_type(ty: &str) -> bool {
    let name = simple_name(ty);
    name == "Throwable" || name.ends_with("Exception") || name.ends_with("Error")
}

fn exception_loses_cause(created: Node<'_>, catch_name: &str, ctx: &CheckCtx<'_>) -> bool {
    let text = &ctx.source.text;
    // Passing the caught exception, its unwrapped cause, or any other Throwable
    // as a constructor argument preserves the cause chain.
    !named_args(created).iter().any(|arg| {
        let arg_text = normalize_ws(node_text(*arg, text));
        if arg_text == catch_name
            || arg_text == format!("{catch_name}.getCause()")
            || arg_text == format!("{catch_name}.getTargetException()")
        {
            return true;
        }
        builtins::expr_type_at(*arg, ctx)
            .as_deref()
            .is_some_and(is_throwable_type)
    })
}

/// 6. Throwing a fresh exception inside `catch` without passing the caught cause.
pub fn exception_lost(ctx: &CheckCtx<'_>, out: &mut Vec<Diagnostic>) {
    let text = &ctx.source.text;
    each_node(ctx.root, "catch_clause", &mut |clause| {
        let Some(param) = child_of_kind(clause, "catch_formal_parameter") else {
            return;
        };
        let Some(name) = declaration_name(param, text) else {
            return;
        };
        let Some(block) = child_of_kind(clause, "block") else {
            return;
        };
        builtins::walk_skipping_nested_scopes(block, &mut |node| {
            if node.kind() != "throw_statement" {
                return;
            }
            let Some(created) = thrown_exception(node, ctx) else {
                return;
            };
            if exception_loses_cause(created, name, ctx) {
                ctx.report_with_fix(
                    "exception-lost",
                    node,
                    format!(
                        "`{}` inside `catch ({name})` discards the original cause `{name}`.",
                        node_text(created, text)
                    ),
                    Some(format!(
                        "Pass `{name}` as the cause, e.g. `new ...Exception(\"msg\", {name})`, or rethrow `{name}`."
                    )),
                    None,
                    out,
                );
            }
        });
    });
}
