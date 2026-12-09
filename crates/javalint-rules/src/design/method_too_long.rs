//! Methods must not exceed a maximum line count.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

use crate::util::child;

const DOCS: &str = r#"
# method-too-long

A method body longer than the limit (default 100 lines) should be split.
Long methods are harder to test, review, and reuse.

```toml
[rules.method-too-long]
max = 50
```
"#;

pub struct MethodTooLong;

impl Rule for MethodTooLong {
    rule_meta!(
        "method-too-long",
        Design,
        Warning,
        "Method bodies must not exceed the maximum line count (default 100).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_declaration", "constructor_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let max = ctx.options().int("max", 100) as usize;
        let node = ctx.node.expect("method node");
        let Some(body) = child(node, "block") else {
            return vec![];
        };
        let start = body.start_position().row + 1;
        let end = body.end_position().row + 1;
        let lines = end - start + 1;
        if lines > max {
            vec![RawFinding::at_node(
                node,
                format!("Method is {lines} lines long (max {max})."),
            )]
        } else {
            vec![]
        }
    }
}
