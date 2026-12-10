//! Call equals on the constant first to avoid NullPointerException.
//!
//! Alibaba manual 【强制】: when comparing against a known value, put the
//! constant on the left of equals — `variable.equals("x")` throws when the
//! variable is null, `"x".equals(variable)` does not.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# equals-constant-first

Put the constant on the left of `equals` (Alibaba manual, mandatory).
`variable.equals("x")` throws NullPointerException when variable is null;
`"x".equals(variable)` returns false.

## Bad

```java
if (input.equals("Y")) { confirm(); }
```

## Good

```java
if ("Y".equals(input)) { confirm(); }
```
"#;

pub struct EqualsConstantFirst;

impl Rule for EqualsConstantFirst {
    rule_meta!(
        "equals-constant-first",
        Errorprone,
        Error,
        "Put constants on the left of equals to avoid NPE (Alibaba: mandatory).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_invocation"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("method_invocation node");
        let text = &ctx.text()[node.byte_range()];

        // Shape: receiver.equals("literal")
        let Some(dot) = text.find(".equals(") else {
            return vec![];
        };
        let receiver = text[..dot].trim();
        if receiver.is_empty() || receiver.starts_with('"') {
            return vec![]; // constant-first already, or chained call
        }
        let mut inner = &text[dot + ".equals(".len()..];
        inner = inner.trim_end().trim_end_matches(')').trim();
        if inner.starts_with('"') {
            vec![RawFinding::at_node(
                node,
                "Put the constant first: use `\"...\".equals(variable)` to avoid NPE.",
            )]
        } else {
            vec![]
        }
    }
}
