//! Abstract class names must start with Abstract or Base.
//!
//! Alibaba manual 【强制】: abstract classes are named AbstractXxx or
//! BaseXxx so readers can tell instantiation rules from the name.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# abstract-class-prefix

Abstract class names must start with `Abstract` or `Base` (Alibaba manual,
mandatory). The prefix tells readers the class is not directly
instantiable.

## Bad

```java
public abstract class OrderProcessor { }
```

## Good

```java
public abstract class AbstractOrderProcessor { }
```
"#;

pub struct AbstractClassPrefix;

impl Rule for AbstractClassPrefix {
    rule_meta!(
        "abstract-class-prefix",
        Naming,
        Error,
        "Abstract classes must start with Abstract or Base (Alibaba: mandatory).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["class_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("class_declaration node");
        // Abstract-ness: the `abstract` modifier keyword in the modifiers child.
        let is_abstract = crate::util::child(node, "modifiers").is_some_and(|mods| {
            let mut cursor = mods.walk();
            let mut found = false;
            for m in mods.children(&mut cursor) {
                if m.kind() == "abstract" {
                    found = true;
                    break;
                }
            }
            found
        });
        if !is_abstract {
            return vec![];
        }
        let Some(name) = node.child_by_field_name("name") else {
            return vec![];
        };
        let name_text = &ctx.text()[name.byte_range()];
        let prefixed = name_text.starts_with("Abstract") || name_text.starts_with("Base");
        if prefixed {
            vec![]
        } else {
            vec![RawFinding::at_node(
                name,
                format!("Abstract class `{name_text}` must start with `Abstract` or `Base`."),
            )]
        }
    }
}
