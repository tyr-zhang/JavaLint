//! Control bodies must use braces, even for a single statement.
//!
//! Alibaba manual 【强制】: braces are mandatory after if/else/for/while/do,
//! even when the body is a single line — bare statements hide scope bugs
//! and break under later edits.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# braces-required

`if` / `else` / `for` / `while` / `do` bodies must always use braces, even
for a single statement (Alibaba manual, mandatory). Brace-less bodies are
the classic source of "the next line isn't part of the loop" bugs.

## Bad

```java
if (condition) execute();
for (int i = 0; i < n; i++) sum += i;
```

## Good

```java
if (condition) {
    execute();
}
for (int i = 0; i < n; i++) {
    sum += i;
}
```
"#;

pub struct BracesRequired;

impl Rule for BracesRequired {
    rule_meta!(
        "braces-required",
        Style,
        Error,
        "if/else/for/while/do bodies must use braces (Alibaba: mandatory).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&[
            "if_statement",
            "for_statement",
            "enhanced_for_statement",
            "while_statement",
            "do_statement",
        ])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("control statement node");
        let body = node
            .child_by_field_name("consequence")
            .or_else(|| node.child_by_field_name("body"));
        match body {
            Some(b) if b.kind() != "block" => vec![RawFinding::at_node(
                b,
                "Control statement body must be wrapped in braces.",
            )],
            _ => vec![],
        }
    }
}
