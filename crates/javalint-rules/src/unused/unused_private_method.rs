//! Private methods that are never called must be removed.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

use crate::util::has_modifier;

const DOCS: &str = r#"
# unused-private-method

A `private` method with no call sites is dead code (the compiler warning
only covers some cases). Remove it or, if it is part of an intended API,
make it package-private with a test.

## Bad

```java
class Report {
    private String format(Date d) { ... }   // nobody calls format
}
```

## Good

```java
class Report {
    // callers: render() uses it, or it is gone
}
```
"#;

pub struct UnusedPrivateMethod;

impl Rule for UnusedPrivateMethod {
    rule_meta!(
        "unused-private-method",
        Unused,
        Warning,
        "Private methods with no call sites must be removed.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("method_declaration node");
        if !has_modifier(node, "private") {
            return vec![];
        }
        // Java 25-style instance main helpers etc. are exempted via usage anyway.
        let Some(name) = node.child_by_field_name("name") else {
            return vec![];
        };
        let word = &ctx.text()[name.byte_range()];
        if crate::util::word_occurrences_except(ctx.text(), name.byte_range(), word) == 0 {
            vec![RawFinding::at_node(
                name,
                format!("Private method `{word}` is never called."),
            )]
        } else {
            vec![]
        }
    }
}
