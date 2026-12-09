//! Private fields that are never read must be removed.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

use crate::util::has_modifier;

const DOCS: &str = r#"
# unused-private-field

A `private` field that is never referenced anywhere carries dead state.
Remove it, or expose the data through behavior if it is genuinely needed.

Note: at the syntax level javalint cannot distinguish reads from writes, so
a field that is only ever written (but mentioned) is not flagged.

## Bad

```java
class Cache {
    private int legacySize;      // never mentioned anywhere
    int capacity() { return 16; }
}
```

## Good

```java
class Cache {
    private int capacity;        // read by capacity()
    int capacity() { return capacity; }
}
```
"#;

pub struct UnusedPrivateField;

impl Rule for UnusedPrivateField {
    rule_meta!(
        "unused-private-field",
        Unused,
        Warning,
        "Private fields that are never referenced must be removed.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["field_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("field_declaration node");
        if !has_modifier(node, "private") {
            return vec![];
        }
        let text = ctx.text();
        let mut cursor = node.walk();
        node.children(&mut cursor)
            .filter(|c| c.kind() == "variable_declarator")
            .filter_map(|d| {
                let name = d.child_by_field_name("name")?;
                let word = &text[name.byte_range()];
                if crate::util::word_occurrences_except(text, name.byte_range(), word) == 0 {
                    Some(RawFinding::at_node(
                        name,
                        format!("Private field `{word}` is never used."),
                    ))
                } else {
                    None
                }
            })
            .collect()
    }
}
