//! Control-flow nesting must not exceed a maximum depth.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};
use javalint_java::walk;

const DOCS: &str = r#"
# deep-nesting

The deepest chain of nested control structures (`if`, loops, `try`,
`switch`) inside a method must stay at or below the limit (default 4).
Deeper nesting is hard to follow; extract methods or invert conditions.

```toml
[rules.deep-nesting]
max = 3
```
"#;

const NESTING_KINDS: &[&str] = &[
    "if_statement",
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
    "try_statement",
    "try_with_resources_statement",
    "switch_statement",
    "switch_expression",
];

fn max_depth(node: tree_sitter::Node<'_>, depth: usize, best: &mut usize) {
    let d = if NESTING_KINDS.contains(&node.kind()) {
        depth + 1
    } else {
        depth
    };
    if d > *best {
        *best = d;
    }
    let mut cursor = node.walk();
    for c in node.children(&mut cursor) {
        max_depth(c, d, best);
    }
}

pub struct DeepNesting;

impl Rule for DeepNesting {
    rule_meta!(
        "deep-nesting",
        Design,
        Warning,
        "Control-flow nesting must not exceed the maximum depth (default 4).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_declaration", "constructor_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let max = ctx.options().int("max", 4) as usize;
        let node = ctx.node.expect("method node");
        let Some(body) = crate::util::child(node, "block") else {
            return vec![];
        };
        // The method body block itself is depth 0; nesting counts inside it.
        let mut best = 0;
        walk(body, &mut |n| max_depth(n, 0, &mut best));
        // Each nesting kind increments depth from the block's children
        // downward; `best` therefore equals the deepest control-chain length.
        if best > max {
            vec![RawFinding::at_node(
                node,
                format!("Nesting depth is {best} (max {max})."),
            )]
        } else {
            vec![]
        }
    }
}
