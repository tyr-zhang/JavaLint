//! Methods and constructors must not take too many parameters.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# too-many-parameters

A method or constructor with more parameters than the limit (default 7)
is hard to call correctly; introduce a parameter object.

```toml
[rules.too-many-parameters]
max = 5
```
"#;

pub struct TooManyParameters;

impl Rule for TooManyParameters {
    rule_meta!(
        "too-many-parameters",
        Design,
        Warning,
        "Methods and constructors must not exceed the maximum parameter count (default 7).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["formal_parameters"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let max = ctx.options().int("max", 7) as usize;
        let node = ctx.node.expect("formal_parameters node");
        let mut cursor = node.walk();
        let count = node
            .children(&mut cursor)
            .filter(|c| c.kind() == "formal_parameter" || c.kind() == "spread_parameter")
            .count();
        if count > max {
            vec![RawFinding::at_node(
                node,
                format!("Method has {count} parameters (max {max})."),
            )]
        } else {
            vec![]
        }
    }
}
