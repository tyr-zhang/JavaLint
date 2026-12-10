//! Catching RuntimeException subclasses is forbidden.
//!
//! Alibaba manual 【强制】: never catch NullPointerException,
//! IndexOutOfBoundsException and other RuntimeException subclasses — they
//! are programming errors that must be prevented, not handled.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

use crate::util::child;

const DOCS: &str = r#"
# no-catch-runtime-exception

Do not catch `RuntimeException` and its library-defined subclasses
(`NullPointerException`, `IndexOutOfBoundsException`, `ClassCastException`,
`ArrayIndexOutOfBoundsException`, `ArrayStoreException`,
`ArithmeticException`, `IllegalStateException`, `IllegalArgumentException`).
These indicate programming errors; the fix is to prevent them with null
checks and bounds checks, not to swallow them.

## Bad

```java
try {
    order.pay();
} catch (NullPointerException e) {   // hides a real bug
    log.warn("ignored");
}
```

## Good

```java
if (order != null) {
    order.pay();
}
```
"#;

const FORBIDDEN: &[&str] = &[
    "RuntimeException",
    "NullPointerException",
    "IndexOutOfBoundsException",
    "ArrayIndexOutOfBoundsException",
    "ClassCastException",
    "ArrayStoreException",
    "ArithmeticException",
    "IllegalStateException",
    "IllegalArgumentException",
    "UnsupportedOperationException",
    "ConcurrentModificationException",
];

pub struct NoCatchRuntimeException;

impl Rule for NoCatchRuntimeException {
    rule_meta!(
        "no-catch-runtime-exception",
        Errorprone,
        Error,
        "Never catch RuntimeException or its library subclasses (Alibaba: mandatory).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["catch_clause"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("catch_clause node");
        let Some(parameter) = child(node, "catch_formal_parameter") else {
            return vec![];
        };
        // The type lives inside a `catch_type` node (a union for multi-catch).
        let Some(catch_type) = child(parameter, "catch_type") else {
            return vec![];
        };
        let mut cursor = catch_type.walk();
        for c in catch_type.children(&mut cursor) {
            if c.kind() == "type_identifier" || c.kind() == "scoped_type_identifier" {
                let name = &ctx.text()[c.byte_range()];
                let simple = name.rsplit('.').next().unwrap_or(name);
                if FORBIDDEN.contains(&simple) {
                    return vec![RawFinding::at_node(
                        parameter,
                        format!(
                            "Do not catch `{simple}`: prevent the RuntimeException instead of handling it."
                        ),
                    )];
                }
            }
        }
        vec![]
    }
}
