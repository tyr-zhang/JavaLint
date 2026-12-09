//! Methods must stay below a cyclomatic complexity threshold.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};
use javalint_java::walk;

const DOCS: &str = r#"
# cyclomatic-complexity

A method whose cyclomatic complexity exceeds the threshold (default 10) has
too many independent paths; decompose it. Counted decision points: `if`,
`for`, `while`, `do`, each `case`, `catch`, `&&`, `||`, ternary `?:`, and
`when` guards.

```toml
[rules.cyclomatic-complexity]
max = 8
```
"#;

const CONTROL_KINDS: &[&str] = &[
    "if_statement",
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
    "catch_clause",
];

fn operator_texts(node: tree_sitter::Node<'_>, text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = node.walk();
    for c in node.children(&mut cursor) {
        if !c.is_named() {
            out.push(text[c.byte_range()].to_string());
        }
    }
    out
}

pub struct CyclomaticComplexity;

impl Rule for CyclomaticComplexity {
    rule_meta!(
        "cyclomatic-complexity",
        Design,
        Warning,
        "Method cyclomatic complexity must not exceed the threshold (default 10).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_declaration", "constructor_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let max = ctx.options().int("max", 10) as usize;
        let node = ctx.node.expect("method node");
        let text = ctx.text();
        let Some(body) = crate::util::child(node, "block") else {
            return vec![];
        };

        // Complexity = 1 + decision points in the method body.
        let mut complexity: usize = 1;
        walk(body, &mut |n| {
            let kind = n.kind();
            if CONTROL_KINDS.contains(&kind)
                || kind == "case"
                || kind == "ternary_expression"
                || kind == "conditional_expression"
                || kind == "when_clause"
            {
                complexity += 1;
            } else if kind == "binary_expression" {
                for op in operator_texts(n, text) {
                    if op == "&&" || op == "||" {
                        complexity += 1;
                    }
                }
            }
        });

        if complexity > max {
            vec![RawFinding::at_node(
                node,
                format!("Cyclomatic complexity is {complexity} (max {max})."),
            )]
        } else {
            vec![]
        }
    }
}
