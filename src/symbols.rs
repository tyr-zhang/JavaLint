//! Lightweight, same-file declaration table used by type-aware rules.
//!
//! This is deliberately not type resolution: it records the declared type
//! text of locals, fields, parameters, and enhanced-for variables so that
//! rules like `Integer == 1` can discriminate without a full compiler model.

use std::collections::HashMap;

use tree_sitter::Node;

use crate::source::{child_of_kind, node_text, simple_name, walk};

#[derive(Debug, Default)]
pub struct Symbols {
    types: HashMap<String, String>,
}

impl Symbols {
    pub fn collect(root: Node<'_>, text: &str) -> Self {
        let mut types = HashMap::new();
        walk(root, &mut |node| {
            if !matches!(
                node.kind(),
                "local_variable_declaration"
                    | "field_declaration"
                    | "formal_parameter"
                    | "enhanced_for_statement"
            ) {
                return;
            }
            let Some(declared) = node.child_by_field_name("type") else {
                return;
            };
            let type_name = simple_name(node_text(declared, text).trim())
                .trim_end_matches("[]")
                .to_string();
            if let Some(name) = node.child_by_field_name("name") {
                if name.kind() == "identifier" {
                    types.insert(node_text(name, text).to_string(), type_name.clone());
                }
            }
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.kind() == "variable_declarator" {
                    let name = child
                        .child_by_field_name("name")
                        .or_else(|| child_of_kind(child, "identifier"));
                    if let Some(name) = name {
                        types.insert(node_text(name, text).to_string(), type_name.clone());
                    }
                }
            }
        });
        Self { types }
    }

    pub fn type_of(&self, name: &str) -> Option<&str> {
        self.types.get(name).map(String::as_str)
    }

    pub fn has_type(&self, name: &str, allowed: &[String]) -> bool {
        self.type_of(name)
            .is_some_and(|actual| allowed.iter().any(|expected| expected == actual))
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &String)> {
        self.types.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::{parse, SourceFile};

    #[test]
    fn collects_local_and_parameter_types() {
        let source = SourceFile::new(
            "A.java".into(),
            "class A { Integer field; void f(Long param) { Integer local = 1; } }".into(),
        );
        let parsed = parse(&source);
        let symbols = Symbols::collect(parsed.tree.root_node(), &source.text);
        assert_eq!(symbols.type_of("field"), Some("Integer"));
        assert_eq!(symbols.type_of("param"), Some("Long"));
        assert_eq!(symbols.type_of("local"), Some("Integer"));
    }
}
