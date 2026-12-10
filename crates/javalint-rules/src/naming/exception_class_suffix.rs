//! Exception classes must end with Exception.
//!
//! Alibaba manual 【强制】: exception class names must end with Exception
//! so call sites read naturally at the catch site.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# exception-class-suffix

Custom exception class names must end with `Exception` (Alibaba manual,
mandatory): `catch (OrderNotFound e)` reads wrong; `OrderNotFoundException`
states what it is.

## Bad

```java
public class OrderNotFound extends RuntimeException { }
```

## Good

```java
public class OrderNotFoundException extends RuntimeException { }
```
"#;

pub struct ExceptionClassSuffix;

impl Rule for ExceptionClassSuffix {
    rule_meta!(
        "exception-class-suffix",
        Naming,
        Error,
        "Exception classes must end with Exception (Alibaba: mandatory).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["class_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("class_declaration node");
        // Extends Exception / RuntimeException / Throwable (by name).
        let Some(superclass) = node.child_by_field_name("superclass") else {
            return vec![];
        };
        let super_text = &ctx.text()[superclass.byte_range()];
        let simple = super_text.rsplit('.').next().unwrap_or(super_text);
        let is_exception = matches!(simple, "Exception" | "RuntimeException" | "Throwable")
            || simple.ends_with("Exception");
        if !is_exception {
            return vec![];
        }
        let Some(name) = node.child_by_field_name("name") else {
            return vec![];
        };
        let name_text = &ctx.text()[name.byte_range()];
        if name_text.ends_with("Exception") {
            vec![]
        } else {
            vec![RawFinding::at_node(
                name,
                format!("Exception class `{name_text}` must end with `Exception`."),
            )]
        }
    }
}
