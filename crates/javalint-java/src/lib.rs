//! Java frontend for javalint. Wraps tree-sitter-java behind a stable,
//! swap-friendly API (see ADR 0001).

use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};

use tree_sitter::{Node, Parser, Tree};

/// A Java source file: text plus a line index for fast line/column lookup.
pub struct SourceFile {
    pub path: PathBuf,
    pub text: String,
    line_starts: Vec<usize>,
}

impl SourceFile {
    pub fn read(path: &Path) -> io::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        Ok(Self::new(path.to_path_buf(), text))
    }

    pub fn new(path: PathBuf, text: String) -> Self {
        let mut line_starts = vec![0usize];
        for (i, b) in text.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(i + 1);
            }
        }
        Self {
            path,
            text,
            line_starts,
        }
    }

    /// 1-based (line, column-in-bytes) for a byte offset.
    pub fn line_col(&self, offset: usize) -> (usize, usize) {
        let line = match self.line_starts.binary_search(&offset) {
            Ok(l) => l,
            Err(l) => l - 1,
        };
        (line + 1, offset - self.line_starts[line] + 1)
    }

    /// 1-based line text, without the trailing newline.
    pub fn line_text(&self, line: usize) -> &str {
        let range = self.line_range(line);
        self.text[range.start..range.end.min(self.text.len())].trim_end_matches('\r')
    }

    /// 1-based byte range of a line, excluding the newline.
    pub fn line_range(&self, line: usize) -> Range<usize> {
        let idx = line.saturating_sub(1);
        let start = self.line_starts[idx];
        let end = if idx + 1 < self.line_starts.len() {
            self.line_starts[idx + 1] - 1
        } else {
            self.text.len()
        };
        start..end.min(self.text.len())
    }

    /// Total number of lines.
    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }
}

/// The result of parsing a source file.
pub struct ParsedFile {
    pub tree: Tree,
    pub has_error: bool,
}

pub fn parse(source: &SourceFile) -> ParsedFile {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .expect("failed to load the Java grammar");
    let tree = parser
        .parse(&source.text, None)
        .expect("tree-sitter returned no tree");
    let has_error = tree.root_node().has_error();
    ParsedFile { tree, has_error }
}

/// Pre-order visit of every node in `node`'s subtree.
pub fn walk<'tree>(node: Node<'tree>, f: &mut impl FnMut(Node<'tree>)) {
    f(node);
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk(child, f);
    }
}

/// Every comment node in the tree (line or block).
pub fn comment_nodes<'tree>(tree: &'tree Tree) -> Vec<Node<'tree>> {
    let mut out = Vec::new();
    walk(tree.root_node(), &mut |n| {
        if n.kind() == "line_comment" || n.kind() == "block_comment" {
            out.push(n);
        }
    });
    out
}

/// The first node that made the parse fail (an `ERROR` node or a missing node).
pub fn first_error_node<'tree>(tree: &'tree Tree) -> Option<Node<'tree>> {
    let mut found: Option<Node<'tree>> = None;
    walk(tree.root_node(), &mut |n| {
        if found.is_none() && (n.kind() == "ERROR" || n.is_missing()) {
            found = Some(n);
        }
    });
    found
}
