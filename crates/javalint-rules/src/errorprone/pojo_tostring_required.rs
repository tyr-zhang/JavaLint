//! Classes with fields should override toString for diagnosability.
//!
//! Alibaba manual 【强制】: POJO classes must override toString so logs and
//! dumps show field values. A class that declares fields but has no
//! toString implementation fails that intent (inherited Object.toString
//! prints only the class name).

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

use crate::util::child;

const DOCS: &str = r#"
# pojo-tostring-required

A class that declares fields should override `toString()` (Alibaba manual,
mandatory for POJOs). Without it, logs and error messages show only
`com.acme.Order@1f2a3b` — useless for diagnosis. A comment explaining why
toString is intentionally omitted does not suppress this rule; suppress
with `javalint-disable-next-line pojo-tostring-required` if truly needed.

Type-free approximation: any class with at least one field declaration and
no `toString` method is flagged; Lombok `@ToString` / `@Data` classes are
exempt (toString is generated).

## Bad

```java
public class Order {
    private String id;    // logs will show Order@1f2a3b
}
```

## Good

```java
public class Order {
    private String id;

    @Override
    public String toString() {
        return "Order{id='" + id + "'}";
    }
}
```
"#;

pub struct PojoToStringRequired;

impl Rule for PojoToStringRequired {
    rule_meta!(
        "pojo-tostring-required",
        Errorprone,
        Warning,
        "Classes with fields should override toString (Alibaba: mandatory for POJOs).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["class_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("class_declaration node");
        let Some(body) = child(node, "class_body") else {
            return vec![];
        };
        // Lombok generates toString.
        if crate::util::has_any_annotation(node, ctx.text(), &["ToString", "Data"]) {
            return vec![];
        }
        let text = ctx.text();
        let mut cursor = body.walk();
        let mut has_field = false;
        let mut has_tostring = false;
        for member in body.children(&mut cursor) {
            if member.kind() == "field_declaration" {
                has_field = true;
            } else if member.kind() == "method_declaration" {
                if let Some(name) = member.child_by_field_name("name") {
                    if &text[name.byte_range()] == "toString" {
                        has_tostring = true;
                    }
                }
            }
        }
        if has_field && !has_tostring {
            vec![RawFinding::at_node(
                node,
                "Class declares fields but does not override toString; logs will be undiagnosable.",
            )]
        } else {
            vec![]
        }
    }
}
