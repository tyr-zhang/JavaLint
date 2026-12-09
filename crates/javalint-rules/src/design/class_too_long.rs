//! Type declarations must not exceed a maximum line count.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# class-too-long

A class, interface, record, or enum declaration longer than the limit
(default 200 lines) is a sign of too many responsibilities; split it.

```toml
[rules.class-too-long]
max = 150
```
"#;

pub struct ClassTooLong;

impl Rule for ClassTooLong {
    rule_meta!(
        "class-too-long",
        Design,
        Warning,
        "Type declarations must not exceed the maximum line count (default 200).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&[
            "class_declaration",
            "interface_declaration",
            "record_declaration",
            "enum_declaration",
        ])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let max = ctx.options().int("max", 200) as usize;
        let node = ctx.node.expect("declaration node");
        let start = node.start_position().row + 1;
        let end = node.end_position().row + 1;
        let lines = end - start + 1;
        if lines > max {
            vec![RawFinding::at_node(
                node,
                format!("Type declaration is {lines} lines long (max {max})."),
            )]
        } else {
            vec![]
        }
    }
}
