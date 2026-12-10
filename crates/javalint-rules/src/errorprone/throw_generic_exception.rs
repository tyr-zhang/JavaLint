//! Throwing raw Exception / RuntimeException / Throwable is forbidden.
//!
//! Alibaba manual 【强制】: define and throw meaningful business exceptions
//! instead of the JDK's generic ones.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

use crate::util::child;

const DOCS: &str = r#"
# throw-generic-exception

Do not throw `Exception`, `RuntimeException`, or `Throwable` directly
(Alibaba manual, mandatory). Callers cannot catch them meaningfully; define
a business exception with context instead.

## Bad

```java
if (order == null) {
    throw new RuntimeException("order not found");
}
```

## Good

```java
if (order == null) {
    throw new OrderNotFoundException(orderId);
}
```
"#;

const GENERIC: &[&str] = &["Exception", "RuntimeException", "Throwable"];

pub struct ThrowGenericException;

impl Rule for ThrowGenericException {
    rule_meta!(
        "throw-generic-exception",
        Errorprone,
        Error,
        "Never throw raw Exception/RuntimeException/Throwable (Alibaba: mandatory).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["throw_statement"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("throw_statement node");
        let Some(creation) = child(node, "object_creation_expression") else {
            return vec![]; // rethrowing a variable is fine
        };
        let mut cursor = creation.walk();
        for c in creation.children(&mut cursor) {
            if c.kind() == "type_identifier" || c.kind() == "scoped_type_identifier" {
                let name = &ctx.text()[c.byte_range()];
                let simple = name.rsplit('.').next().unwrap_or(name);
                if GENERIC.contains(&simple) {
                    return vec![RawFinding::at_node(
                        creation,
                        format!(
                            "Do not throw the generic `{simple}` directly; throw a meaningful exception type."
                        ),
                    )];
                }
            }
        }
        vec![]
    }
}
