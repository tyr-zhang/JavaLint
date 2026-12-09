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
