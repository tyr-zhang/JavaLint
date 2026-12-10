//! POJO boolean fields must not use an `is` prefix.
//!
//! Alibaba manual 【强制】: name boolean POJO attributes without the `is`
//! prefix — some frameworks' RPC serialization loses the property when the
//! getter becomes `isXxx`.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

use crate::util::field_text;

fn is_boolean_field(node: tree_sitter::Node<'_>, text: &str) -> bool {
    let mut cursor = node.walk();
    let mut found = false;
    for c in node.children(&mut cursor) {
        let is_bool = (c.kind() == "boolean_type" && &text[c.byte_range()] == "boolean")
            || (c.kind() == "type_identifier" && &text[c.byte_range()] == "Boolean");
        if is_bool {
            found = true;
            break;
        }
    }
    found
}

const DOCS: &str = r#"
# boolean-pojo-no-is-prefix

POJO boolean attributes must not start with `is` (Alibaba manual,
mandatory). `isSuccess` produces getter `isSuccess()`, which some RPC
frameworks deserialize as property `success` — dropping the flag entirely.

## Bad

```java
private boolean isSuccess;
```

## Good

```java
private boolean success;
```
"#;

pub struct BooleanPojoNoIsPrefix;

impl Rule for BooleanPojoNoIsPrefix {
    rule_meta!(
        "boolean-pojo-no-is-prefix",
        Naming,
        Error,
        "Boolean POJO fields must not use the is prefix (Alibaba: mandatory).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["field_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("field_declaration node");
        if !is_boolean_field(node, ctx.text()) {
            return vec![];
        }
        let text = ctx.text();
        let mut cursor = node.walk();
        node.children(&mut cursor)
            .filter(|c| c.kind() == "variable_declarator")
            .filter_map(|d| {
                let name_node = d.child_by_field_name("name")?;
                let name = field_text(d, text, "name")?;
                let looks_like_is = name.len() > 2
                    && name.starts_with("is")
                    && name.as_bytes()[2].is_ascii_uppercase();
                if looks_like_is {
                    Some(RawFinding::at_node(
                        name_node,
                        format!("Boolean field `{name}` must drop the is prefix (POJO rule)."),
                    ))
                } else {
                    None
                }
            })
            .collect()
    }
}
