//! Shared helpers for rule implementations.

use tree_sitter::Node;

/// Text of a child reached by field name.
pub fn field_text<'a>(node: Node<'_>, text: &'a str, field: &str) -> Option<&'a str> {
    node.child_by_field_name(field)
        .map(|c| &text[c.byte_range()])
}

/// First child of the given node kind.
pub fn child<'tree>(node: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    let mut cursor = node.walk();
    let mut result = None;
    for c in node.children(&mut cursor) {
        if c.kind() == kind {
            result = Some(c);
            break;
        }
    }
    result
}

/// Whether the node's `modifiers` child contains the given keyword kind
/// (e.g. `"private"`, `"static"`, `"final"`).
pub fn has_modifier(node: Node<'_>, kind: &str) -> bool {
    let Some(mods) = child(node, "modifiers") else {
        return false;
    };
    let mut cursor = mods.walk();
    let mut found = false;
    for m in mods.children(&mut cursor) {
        if m.kind() == kind {
            found = true;
            break;
        }
    }
    found
}

pub fn is_pascal_case(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_uppercase() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric())
}

pub fn is_lower_camel_case(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric())
}

pub fn is_upper_snake_case(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_uppercase() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit())
}

pub fn is_lowercase_segment(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit())
}

/// Whether the node's `modifiers` child contains any annotation whose
/// simple name (last dot-segment, before `(`) matches one of `names`.
pub fn has_any_annotation(node: Node<'_>, text: &str, names: &[&str]) -> bool {
    let Some(mods) = child(node, "modifiers") else {
        return false;
    };
    let mut cursor = mods.walk();
    let mut found = false;
    for m in mods.children(&mut cursor) {
        if m.kind() == "marker_annotation" || m.kind() == "annotation" {
            let raw = &text[m.byte_range()];
            let name = raw.trim_start_matches('@');
            let name = name.split(['(', ' ', '\t']).next().unwrap_or("");
            let simple = name.rsplit('.').next().unwrap_or(name);
            if names.contains(&simple) {
                found = true;
                break;
            }
        }
    }
    found
}

/// Walks up from `node` to the nearest enclosing `class_declaration`.
pub fn enclosing_class<'tree>(node: Node<'tree>) -> Option<Node<'tree>> {
    let mut current = node.parent();
    while let Some(n) = current {
        if n.kind() == "class_declaration" {
            return Some(n);
        }
        current = n.parent();
    }
    None
}

/// Number of word-boundary occurrences of `word` in `text` starting at
/// byte offset `from`. A word boundary is a non-identifier character
/// (letters, digits, `_`, `$` count as identifier characters).
pub fn word_occurrences_after(text: &str, from: usize, word: &str) -> usize {
    if word.is_empty() {
        return 0;
    }
    let bytes = text.as_bytes();
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$';
    let wb = word.as_bytes();
    let mut count = 0;
    let mut i = from.min(bytes.len());
    while i + wb.len() <= bytes.len() {
        if &bytes[i..i + wb.len()] == wb {
            let before_ok = i == 0 || !is_ident(bytes[i - 1]);
            let after_idx = i + wb.len();
            let after_ok = after_idx == bytes.len() || !is_ident(bytes[after_idx]);
            if before_ok && after_ok {
                count += 1;
                i += wb.len();
                continue;
            }
        }
        i += 1;
    }
    count
}

/// Occurrences of `word` in the whole text except those inside
/// `self_range` (the declaration's own name). Usage may appear before or
/// after a declaration in Java, so both sides count.
pub fn word_occurrences_except(
    text: &str,
    self_range: std::ops::Range<usize>,
    word: &str,
) -> usize {
    let before = word_occurrences_after(&text[..self_range.start], 0, word);
    let after = word_occurrences_after(text, self_range.end, word);
    before + after
}

/// The name of the invoked method: the identifier immediately preceding
/// the argument list. Robust against nested/chained calls, unlike text
/// substring matching (`.executeQuery(...).next()` must not re-match).
pub fn invoked_name<'a>(node: Node<'_>, text: &'a str) -> Option<&'a str> {
    let mut cursor = node.walk();
    let children: Vec<_> = node.children(&mut cursor).collect();
    for pair in children.windows(2) {
        if pair[1].kind() == "argument_list" && pair[0].kind() == "identifier" {
            return Some(&text[pair[0].byte_range()]);
        }
    }
    None
}

/// The argument_list child of a method invocation, if any.
pub fn arguments_of<'tree>(node: Node<'tree>) -> Option<Node<'tree>> {
    let mut cursor = node.walk();
    let mut result = None;
    for c in node.children(&mut cursor) {
        if c.kind() == "argument_list" {
            result = Some(c);
            break;
        }
    }
    result
}

/// Word-boundary identifier names appearing in `text` (outside string
/// literals). Used for intra-procedural taint heuristics.
pub fn identifiers_outside_strings(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$';
    let mut out = Vec::new();
    let mut in_string = false;
    let mut start: Option<usize> = None;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' {
            in_string = !in_string;
            if let Some(s) = start.take() {
                push_ident(&mut out, &text[s..i]);
            }
            i += 1;
            continue;
        }
        if in_string {
            i += 1;
            continue;
        }
        if is_ident(b) {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(s) = start.take() {
            push_ident(&mut out, &text[s..i]);
        }
        i += 1;
    }
    if let Some(s) = start.take() {
        push_ident(&mut out, &text[s..]);
    }
    out
}

fn push_ident(out: &mut Vec<String>, word: &str) {
    if !word.is_empty() && !out.contains(&word.to_string()) {
        out.push(word.to_string());
    }
}
