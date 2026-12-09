//! Method names must be lowerCamelCase.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

use crate::util::{field_text, is_lower_camel_case};

const DOCS: &str = r#"
# method-name-camel-case

Method names must be lowerCamelCase (`loadOrder`). Constructors are separate
declarations and are exempt.

## Bad

```java
class Repo {
    Order Load_Order() { return null; }
}
```

## Good

```java
class Repo {
    Order loadOrder() { return null; }
}
```
"#;

pub struct MethodNameCamelCase;

impl Rule for MethodNameCamelCase {
    rule_meta!(
        "method-name-camel-case",
        Naming,
        Warning,
        "Method names must be lowerCamelCase.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("method_declaration node");
        let name = field_text(node, ctx.text(), "name").unwrap_or_default();
        if is_lower_camel_case(name) {
            vec![]
        } else {
            let name_node = node.child_by_field_name("name").expect("name field");
            vec![RawFinding::at_node(
                name_node,
                format!("Method name `{name}` should be lowerCamelCase."),
            )]
        }
    }
}
