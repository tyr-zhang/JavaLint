//! Lexically scoped same-file symbol table + import resolver.
//!
//! Tracks declared types of fields, parameters, locals, enhanced-for variables,
//! catch parameters, and try-with-resources variables per lexical scope, so
//! identical variable names in sibling methods never pollute each other.

use std::collections::HashMap;

use tree_sitter::Node;

use crate::source::{child_of_kind, node_text, simple_name};

#[derive(Debug)]
struct Scope {
    start: usize,
    end: usize,
    parent: Option<usize>,
    vars: HashMap<String, String>,
}

#[derive(Debug, Default)]
pub struct Symbols {
    scopes: Vec<Scope>,
    /// Simple class name -> full qualified name (from `import foo.bar.Baz;`).
    imports: HashMap<String, String>,
    /// Wildcard package imports (e.g. `java.util`).
    wildcard_imports: Vec<String>,
    /// Static member imports: member name -> owner FQN (e.g. `sleep -> java.lang.Thread`).
    static_imports: HashMap<String, String>,
    /// Static wildcard imports: owner FQN (e.g. `java.lang.Thread`).
    static_wildcard_imports: Vec<String>,
}

impl Symbols {
    pub fn collect(root: Node<'_>, text: &str) -> Self {
        let mut symbols = Self::default();
        let root_scope = symbols.push_scope(root.start_byte(), root.end_byte(), None);
        symbols.visit(root, text, root_scope);
        symbols
    }

    fn push_scope(&mut self, start: usize, end: usize, parent: Option<usize>) -> usize {
        let id = self.scopes.len();
        self.scopes.push(Scope {
            start,
            end,
            parent,
            vars: HashMap::new(),
        });
        id
    }

    fn visit(&mut self, node: Node<'_>, text: &str, current_scope: usize) {
        if node.kind() == "import_declaration" {
            self.record_import(node, text);
            return;
        }

        // Record declarations into the appropriate scope before recursing.
        let child_scope = if is_scope_node(node.kind()) {
            self.push_scope(node.start_byte(), node.end_byte(), Some(current_scope))
        } else {
            current_scope
        };

        match node.kind() {
            "field_declaration" | "local_variable_declaration" | "resource" => {
                self.record_typed_declarators(node, text, current_scope);
            }
            "formal_parameter" | "spread_parameter" => {
                // Parameters belong to the enclosing method/constructor/lambda scope.
                self.record_param(node, text, current_scope);
            }
            "enhanced_for_statement" => {
                self.record_typed_name(node, text, child_scope);
            }
            "catch_clause" => {
                if let Some(param) = child_of_kind(node, "catch_formal_parameter") {
                    self.record_catch_param(param, text, child_scope);
                }
            }
            _ => {}
        }

        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.visit(child, text, child_scope);
        }
    }

    fn record_import(&mut self, node: Node<'_>, text: &str) {
        let raw = node_text(node, text).trim();
        let trimmed = raw
            .strip_prefix("import")
            .unwrap_or(raw)
            .trim()
            .trim_end_matches(';')
            .trim();
        let (is_static, path) = if let Some(rest) = trimmed.strip_prefix("static ") {
            (true, rest.trim())
        } else {
            (false, trimmed)
        };
        if let Some(prefix) = path.strip_suffix(".*") {
            if is_static {
                self.static_wildcard_imports.push(prefix.to_string());
            } else {
                self.wildcard_imports.push(prefix.to_string());
            }
        } else if is_static {
            if let Some((owner, member)) = path.rsplit_once('.') {
                self.static_imports
                    .insert(member.to_string(), owner.to_string());
            }
        } else {
            let simple = simple_name(path);
            self.imports.insert(simple.to_string(), path.to_string());
        }
    }

    fn record_typed_declarators(&mut self, node: Node<'_>, text: &str, scope_id: usize) {
        let Some(declared) = node.child_by_field_name("type") else {
            return;
        };
        let type_name = normalize_type_name(node_text(declared, text));
        if type_name.is_empty() || type_name == "var" {
            // Try simple `var x = new Foo()` / `var x = "abc"` inference.
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.kind() == "variable_declarator" {
                    let name = child
                        .child_by_field_name("name")
                        .or_else(|| child_of_kind(child, "identifier"));
                    if let (Some(name), Some(value)) = (name, child.child_by_field_name("value")) {
                        if let Some(inferred) = infer_expr_type(value, text) {
                            self.scopes[scope_id]
                                .vars
                                .insert(node_text(name, text).to_string(), inferred);
                        }
                    }
                }
            }
            return;
        }
        if let Some(name) = node.child_by_field_name("name") {
            if name.kind() == "identifier" {
                self.scopes[scope_id]
                    .vars
                    .insert(node_text(name, text).to_string(), type_name.clone());
            }
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "variable_declarator" {
                let name = child
                    .child_by_field_name("name")
                    .or_else(|| child_of_kind(child, "identifier"));
                if let Some(name) = name {
                    self.scopes[scope_id]
                        .vars
                        .insert(node_text(name, text).to_string(), type_name.clone());
                }
            }
        }
    }

    fn record_param(&mut self, node: Node<'_>, text: &str, scope_id: usize) {
        let Some(declared) = node.child_by_field_name("type") else {
            return;
        };
        let type_name = normalize_type_name(node_text(declared, text));
        if let Some(name) = node.child_by_field_name("name") {
            if name.kind() == "identifier" {
                self.scopes[scope_id]
                    .vars
                    .insert(node_text(name, text).to_string(), type_name);
                return;
            }
        }
        if let Some(declarator) = child_of_kind(node, "variable_declarator") {
            if let Some(name) = declarator
                .child_by_field_name("name")
                .or_else(|| child_of_kind(declarator, "identifier"))
            {
                self.scopes[scope_id]
                    .vars
                    .insert(node_text(name, text).to_string(), type_name);
            }
        }
    }

    fn record_typed_name(&mut self, node: Node<'_>, text: &str, scope_id: usize) {
        let Some(declared) = node.child_by_field_name("type") else {
            return;
        };
        let type_name = normalize_type_name(node_text(declared, text));
        if let Some(name) = node.child_by_field_name("name") {
            if name.kind() == "identifier" {
                self.scopes[scope_id]
                    .vars
                    .insert(node_text(name, text).to_string(), type_name);
            }
        }
    }

    fn record_catch_param(&mut self, node: Node<'_>, text: &str, scope_id: usize) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let Some(ty) = child_of_kind(node, "catch_type") else {
            return;
        };
        let raw = node_text(ty, text).split('|').next().unwrap_or("");
        let type_name = normalize_type_name(raw);
        if !type_name.is_empty() {
            self.scopes[scope_id]
                .vars
                .insert(node_text(name, text).to_string(), type_name);
        }
    }

    /// Look up the declared type of `name` visible at `byte_offset`.
    pub fn type_of_at(&self, name: &str, byte_offset: usize) -> Option<&str> {
        let mut best: Option<(usize, usize)> = None;
        for (id, scope) in self.scopes.iter().enumerate() {
            if byte_offset >= scope.start && byte_offset <= scope.end {
                let span = scope.end - scope.start;
                if best.is_none_or(|(_, best_span)| span <= best_span) {
                    best = Some((id, span));
                }
            }
        }
        let mut cursor = best.map(|(id, _)| id);
        while let Some(id) = cursor {
            if let Some(ty) = self.scopes[id].vars.get(name) {
                return Some(ty.as_str());
            }
            cursor = self.scopes[id].parent;
        }
        None
    }

    /// Fallback lookup when no byte offset is available (returns first matching scope).
    #[cfg(test)]
    pub fn type_of(&self, name: &str) -> Option<&str> {
        self.scopes
            .iter()
            .find_map(|scope| scope.vars.get(name).map(String::as_str))
    }

    /// Infer type of an AST expression node at its position.
    pub fn expr_type(&self, node: Node<'_>, text: &str) -> Option<String> {
        match node.kind() {
            "identifier" => self
                .type_of_at(node_text(node, text), node.start_byte())
                .map(str::to_string),
            "field_access" => {
                // Only resolve `this.field` safely to avoid unrelated receiver collisions.
                let obj = node.child_by_field_name("object")?;
                let field = node.child_by_field_name("field")?;
                if node_text(obj, text) == "this" {
                    self.type_of_at(node_text(field, text), node.start_byte())
                        .map(str::to_string)
                } else {
                    None
                }
            }
            _ => infer_expr_type(node, text),
        }
    }

    pub fn expr_has_type(&self, node: Node<'_>, text: &str, allowed: &[String]) -> bool {
        self.expr_type(node, text).is_some_and(|actual| {
            allowed
                .iter()
                .any(|expected| type_matches(&actual, expected, self))
        })
    }

    /// Resolve a simple type name via explicit `import` declarations.
    pub fn resolve_import(&self, simple: &str) -> Option<&str> {
        self.imports.get(simple).map(String::as_str)
    }

    /// Return the static import owner (e.g. `java.lang.Thread`) for an unqualified method call.
    pub fn static_import_owner(&self, member: &str) -> Option<&str> {
        self.static_imports.get(member).map(String::as_str)
    }

    pub fn static_wildcard_owners(&self) -> &[String] {
        &self.static_wildcard_imports
    }

    pub fn wildcard_imports(&self) -> &[String] {
        &self.wildcard_imports
    }
}

fn is_scope_node(kind: &str) -> bool {
    matches!(
        kind,
        "class_body"
            | "interface_body"
            | "enum_body"
            | "method_declaration"
            | "constructor_declaration"
            | "compact_constructor_declaration"
            | "block"
            | "for_statement"
            | "enhanced_for_statement"
            | "try_with_resources_statement"
            | "catch_clause"
            | "lambda_expression"
    )
}

pub fn normalize_type_name(raw: &str) -> String {
    let without_generics = raw.split('<').next().unwrap_or(raw).trim();
    let without_array = without_generics.trim_end_matches("[]").trim();
    simple_name(without_array).to_string()
}

pub fn infer_expr_type(node: Node<'_>, text: &str) -> Option<String> {
    match node.kind() {
        "string_literal" | "text_block" => Some("String".to_string()),
        "object_creation_expression" => {
            let ty = node.child_by_field_name("type")?;
            let name = normalize_type_name(node_text(ty, text));
            (!name.is_empty()).then_some(name)
        }
        "method_invocation" => {
            let name = node.child_by_field_name("name")?;
            let obj = node.child_by_field_name("object")?;
            if node_text(name, text) == "valueOf" {
                let owner = normalize_type_name(node_text(obj, text));
                if !owner.is_empty() {
                    return Some(owner);
                }
            }
            None
        }
        "parenthesized_expression" => {
            let mut cursor = node.walk();
            let inner = node.children(&mut cursor).find(|c| c.is_named())?;
            infer_expr_type(inner, text)
        }
        _ => None,
    }
}

fn type_matches(actual: &str, expected: &str, symbols: &Symbols) -> bool {
    if actual == expected || simple_name(expected) == actual {
        // If expected is fully qualified (e.g. `java.util.Random`), verify import when present.
        if expected.contains('.') {
            if let Some(imported) = symbols.resolve_import(actual) {
                return imported == expected;
            }
            let pkg = expected.rsplit_once('.').map(|(p, _)| p).unwrap_or("");
            if pkg == "java.lang" {
                return true;
            }
            return symbols.wildcard_imports().iter().any(|w| w == pkg);
        }
        return true;
    }
    false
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

    #[test]
    fn sibling_methods_do_not_pollute_each_other() {
        let src = concat!(
            "class A {\n",
            "  void m1() { Integer x = 1; if (x == 1) {} }\n",
            "  void m2() { int x = 1; if (x == 1) {} }\n",
            "}\n",
        );
        let source = SourceFile::new("A.java".into(), src.into());
        let parsed = parse(&source);
        let symbols = Symbols::collect(parsed.tree.root_node(), &source.text);
        let pos1 = src.find("if (x == 1)").unwrap() + 4;
        let pos2 = src.rfind("if (x == 1)").unwrap() + 4;
        assert_eq!(symbols.type_of_at("x", pos1), Some("Integer"));
        assert_eq!(symbols.type_of_at("x", pos2), Some("int"));
    }

    #[test]
    fn parses_static_and_regular_imports() {
        let src = concat!(
            "import java.util.Random;\n",
            "import static java.lang.Thread.sleep;\n",
            "class A {}\n",
        );
        let source = SourceFile::new("A.java".into(), src.into());
        let parsed = parse(&source);
        let symbols = Symbols::collect(parsed.tree.root_node(), &source.text);
        assert_eq!(symbols.resolve_import("Random"), Some("java.util.Random"));
        assert_eq!(
            symbols.static_import_owner("sleep"),
            Some("java.lang.Thread")
        );
    }
}
