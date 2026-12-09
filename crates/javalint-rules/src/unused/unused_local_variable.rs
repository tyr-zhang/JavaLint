//! Local variables that are never read must be removed.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};
use tree_sitter::Node;

const DOCS: &str = r#"
# unused-local-variable

A local variable whose value is never read after assignment is dead code:
the computation is wasted and the reader wonders why it exists.

## Bad

```java
int total = compute();   // never read afterwards
return done;
```

## Good

Remove the variable, or return/use the computed value.
"#;

fn unused_declarators(node: Node<'_>, text: &str) -> Vec<RawFinding> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .filter(|c| c.kind() == "variable_declarator")
        .filter_map(|d| {
            let name = d.child_by_field_name("name")?;
            let word = &text[name.byte_range()];
            if crate::util::word_occurrences_after(text, name.end_byte(), word) == 0 {
                Some(RawFinding::at_node(
                    name,
                    format!("Local variable `{word}` is never used."),
                ))
            } else {
                None
            }
        })
        .collect()
}

pub struct UnusedLocalVariable;

impl Rule for UnusedLocalVariable {
    rule_meta!(
        "unused-local-variable",
        Unused,
        Warning,
        "Local variables that are never read must be removed.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["local_variable_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        unused_declarators(ctx.node.expect("local_variable_declaration"), ctx.text())
    }
}
