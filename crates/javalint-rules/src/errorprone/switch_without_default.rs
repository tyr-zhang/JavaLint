//! Switch statements and expressions must have a default branch.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};
use javalint_java::walk;

use crate::util::child;

const DOCS: &str = r#"
# switch-without-default

Every `switch` must handle the default case, either explicitly or via a
sealed pattern-match that the compiler proves exhaustive. A missing default
silently ignores unexpected values.

## Bad

```java
switch (status) {
    case ACTIVE -> start();
    case IDLE -> stop();
    // what if status is PAUSED?
}
```

## Good

```java
switch (status) {
    case ACTIVE -> start();
    case IDLE -> stop();
    default -> log.warn("unexpected status: " + status);
}
```
"#;

pub struct SwitchWithoutDefault;

impl Rule for SwitchWithoutDefault {
    rule_meta!(
        "switch-without-default",
        Errorprone,
        Warning,
        "Switch statements must include a default branch.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["switch_statement", "switch_expression"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("switch node");
        let Some(block) = child(node, "switch_block") else {
            return vec![];
        };
        let mut has_default = false;
        walk(block, &mut |n| {
            // `default` is an anonymous keyword token in the grammar.
            if n.kind() == "default" && !n.is_named() {
                has_default = true;
            }
        });
        if has_default {
            vec![]
        } else {
            vec![RawFinding::at_node(block, "Switch has no default branch.")]
        }
    }
}
