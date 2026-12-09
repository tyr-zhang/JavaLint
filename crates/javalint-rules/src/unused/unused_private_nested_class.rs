//! Private nested classes that are never used must be removed.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};


const DOCS: &str = r#"
# unused-private-nested-class

A `private` (or package-private) nested class that is never instantiated or
referenced is dead code.

## Bad

```java
class Parser {
    private static class Helper { ... }   // never referenced
}
```

## Good

Remove `Helper`, or use it.
"#;

pub struct UnusedPrivateNestedClass;

impl Rule for UnusedPrivateNestedClass {
    rule_meta!(
        "unused-private-nested-class",
        Unused,
        Warning,
        "Unused private nested classes must be removed.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["class_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("class_declaration node");
        // Only nested classes (inside a class body), never top-level types.
        if node.parent().map(|p| p.kind()) != Some("class_body") {
            return vec![];
        }
        if !crate::util::has_modifier(node, "private") {
            return vec![];
        }
        let Some(name) = node.child_by_field_name("name") else {
            return vec![];
        };
        let word = &ctx.text()[name.byte_range()];
        if crate::util::word_occurrences_except(ctx.text(), name.byte_range(), word) == 0 {
            vec![RawFinding::at_node(
                name,
                format!("Private nested class `{word}` is never used."),
            )]
        } else {
            vec![]
        }
    }
}
