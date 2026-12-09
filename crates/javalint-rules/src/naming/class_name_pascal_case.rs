//! Type names (classes, interfaces, records, enums) must be PascalCase.

use crate::util::{field_text, is_pascal_case};
use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# class-name-pascal-case

Class, interface, record, and enum names must be PascalCase (`OrderService`).

## Bad

```java
public class orderService {}
public interface http_client {}
```

## Good

```java
public class OrderService {}
public interface HttpClient {}
```
"#;

pub struct ClassNamePascalCase;

impl Rule for ClassNamePascalCase {
    rule_meta!(
        "class-name-pascal-case",
        Naming,
        Warning,
        "Class, interface, record, and enum names must be PascalCase.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&[
            "class_declaration",
            "interface_declaration",
            "record_declaration",
            "enum_declaration",
        ])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("declaration node");
        let Some(name_node) = node.child_by_field_name("name") else {
            return vec![];
        };
        let name = field_text(node, ctx.text(), "name").unwrap_or_default();
        if is_pascal_case(name) {
            vec![]
        } else {
            vec![RawFinding::at_node(
                name_node,
                format!("Type name `{name}` should be PascalCase."),
            )]
        }
    }
}
