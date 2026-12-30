//! Java source text and tree-sitter parsing helpers.

use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};

use tree_sitter::{Node, Parser, Tree};

pub struct SourceFile {
    pub path: PathBuf,
    pub text: String,
    line_starts: Vec<usize>,
}

impl SourceFile {
    pub fn read(path: &Path) -> io::Result<Self> {
        Ok(Self::new(
            path.to_path_buf(),
            std::fs::read_to_string(path)?,
        ))
    }

    pub fn new(path: PathBuf, text: String) -> Self {
        let mut line_starts = vec![0usize];
        for (index, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push(index + 1);
            }
        }
        Self {
            path,
            text,
            line_starts,
        }
    }

    /// 1-based (line, column in bytes) for a byte offset.
    pub fn line_col(&self, offset: usize) -> (usize, usize) {
        let line = match self.line_starts.binary_search(&offset) {
            Ok(line) => line,
            Err(next) => next.saturating_sub(1),
        };
        (line + 1, offset - self.line_starts[line] + 1)
    }

    pub fn line_text(&self, line: usize) -> &str {
        let range = self.line_range(line);
        &self.text[range.start..range.end.min(self.text.len())]
    }

    pub fn line_range(&self, line: usize) -> Range<usize> {
        let index = line.saturating_sub(1).min(self.line_starts.len() - 1);
        let start = self.line_starts[index];
        let end = if index + 1 < self.line_starts.len() {
            self.line_starts[index + 1] - 1
        } else {
            self.text.len()
        };
        start..end.min(self.text.len())
    }

    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }
}

pub struct ParsedFile {
    pub tree: Tree,
    pub has_error: bool,
}

pub fn new_parser() -> Parser {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .expect("failed to load tree-sitter-java");
    parser
}

pub fn parse_with(parser: &mut Parser, source: &SourceFile) -> ParsedFile {
    let tree = parser
        .parse(&source.text, None)
        .expect("tree-sitter returned no tree");
    let has_error = tree.root_node().has_error();
    ParsedFile { tree, has_error }
}

pub fn parse(source: &SourceFile) -> ParsedFile {
    let mut parser = new_parser();
    parse_with(&mut parser, source)
}

pub fn walk<'tree>(node: Node<'tree>, visit: &mut impl FnMut(Node<'tree>)) {
    visit(node);
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk(child, visit);
    }
}

pub fn child_of_kind<'tree>(node: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    let mut cursor = node.walk();
    let found = node.children(&mut cursor).find(|c| c.kind() == kind);
    found
}

pub fn node_text<'text>(node: Node<'_>, text: &'text str) -> &'text str {
    &text[node.byte_range()]
}

/// Method name of a `method_invocation`: the identifier immediately before
/// `argument_list`. Never match a whole call by substring — nested and
/// chained calls would be double-reported.
pub fn invoked_name<'text>(node: Node<'_>, text: &'text str) -> Option<&'text str> {
    if let Some(name) = node.child_by_field_name("name") {
        if name.kind() == "identifier" {
            return Some(node_text(name, text));
        }
    }
    let mut cursor = node.walk();
    let children: Vec<_> = node.children(&mut cursor).collect();
    for pair in children.windows(2) {
        if pair[1].kind() == "argument_list" && pair[0].kind() == "identifier" {
            return Some(node_text(pair[0], text));
        }
    }
    None
}

/// Extract simple annotation names attached to a declaration node (via its `modifiers` child).
pub fn node_annotations<'text>(node: Node<'_>, text: &'text str) -> Vec<&'text str> {
    let Some(modifiers) = child_of_kind(node, "modifiers") else {
        return Vec::new();
    };
    let mut names = Vec::new();
    let mut cursor = modifiers.walk();
    for child in modifiers.children(&mut cursor) {
        if matches!(child.kind(), "marker_annotation" | "annotation") {
            let raw = node_text(child, text);
            let name = raw
                .trim_start_matches('@')
                .split(['(', ' ', '\t', '\n'])
                .next()
                .unwrap_or("");
            if !name.is_empty() {
                names.push(simple_name(name));
            }
        }
    }
    names
}

/// Extract modifier keywords (`public`, `private`, `static`, `final`, etc.) on a declaration node.
pub fn node_modifiers<'text>(node: Node<'_>, text: &'text str) -> Vec<&'text str> {
    let Some(modifiers) = child_of_kind(node, "modifiers") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut cursor = modifiers.walk();
    for child in modifiers.children(&mut cursor) {
        if !matches!(child.kind(), "marker_annotation" | "annotation") {
            let kw = node_text(child, text).trim();
            if !kw.is_empty() {
                out.push(kw);
            }
        }
    }
    out
}

pub fn first_error_node<'tree>(tree: &'tree Tree) -> Option<Node<'tree>> {
    let mut found = None;
    walk(tree.root_node(), &mut |node| {
        if found.is_none() && (node.kind() == "ERROR" || node.is_missing()) {
            found = Some(node);
        }
    });
    found
}

pub fn simple_name(text: &str) -> &str {
    text.rsplit('.').next().unwrap_or(text)
}

/// Pretty-print a tree-sitter AST for `javalint ast <file>` debugging.
pub fn format_ast(root: Node<'_>, source: &SourceFile) -> String {
    let mut out = String::new();
    format_ast_node(root, source, None, 0, &mut out);
    out
}

fn format_ast_node(
    node: Node<'_>,
    source: &SourceFile,
    field: Option<&str>,
    depth: usize,
    out: &mut String,
) {
    if !node.is_named() {
        return;
    }
    let indent = "  ".repeat(depth);
    let (line, col) = source.line_col(node.start_byte());
    let prefix = match field {
        Some(name) => format!("{name}: "),
        None => String::new(),
    };
    let mut snippet = node_text(node, &source.text)
        .replace('\n', "\\n")
        .trim()
        .to_string();
    if snippet.chars().count() > 48 {
        snippet = snippet.chars().take(48).collect::<String>() + "...";
    }
    if node.named_child_count() == 0 {
        out.push_str(&format!(
            "{indent}{prefix}{} [{}:{}] {:?}\n",
            node.kind(),
            line,
            col,
            snippet
        ));
    } else {
        out.push_str(&format!(
            "{indent}{prefix}{} [{}:{}]\n",
            node.kind(),
            line,
            col
        ));
    }
    let mut cursor = node.walk();
    for (index, child) in node.children(&mut cursor).enumerate() {
        let child_field = node.field_name_for_child(index as u32);
        format_ast_node(child, source, child_field, depth + 1, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_col_is_one_based() {
        let source = SourceFile::new(PathBuf::from("A.java"), "a\nb\n".to_string());
        assert_eq!(source.line_col(0), (1, 1));
        assert_eq!(source.line_col(2), (2, 1));
        assert_eq!(source.line_count(), 3);
    }

    #[test]
    fn parses_valid_class() {
        let source = SourceFile::new(
            PathBuf::from("A.java"),
            "class A { void f() { System.out.println(1); } }".to_string(),
        );
        assert!(!parse(&source).has_error);
    }
}
