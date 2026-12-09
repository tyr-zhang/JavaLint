//! Local variable names must be lowerCamelCase.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};
use tree_sitter::Node;

use crate::util::{field_text, is_lower_camel_case};

fn check_declarators<'tree>(node: Node<'tree>, text: &str) -> Vec<RawFinding> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .filter(|c| c.kind() == "variable_declarator")
        .filter_map(|d| {
            let name_node = d.child_by_field_name("name")?;
            let name = &text[name_node.byte_range()];
            if is_lower_camel_case(name) {
                None
            } else {
                Some(RawFinding::at_node(
                    name_node,
                    format!("Local variable `{name}` should be lowerCamelCase."),
                ))
            }
        })
        .collect()
}

const DOCS: &str = r#"
# variable-name-camel-case

Local variables (including `for`-each variables) must be lowerCamelCase
(`orderCount`).

## Bad

```java
int OrderCount = 0;
for (String name : names) {}
```

## Good

```java
int orderCount = 0;
for (String item : items) {}
```
"#;

pub struct VariableNameCamelCase;

impl Rule for VariableNameCamelCase {
    rule_meta!(
        "variable-name-camel-case",
        Naming,
        Warning,
        "Local variable names must be lowerCamelCase.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["local_variable_declaration", "enhanced_for_statement"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("variable node");
        let text = ctx.text();
        if node.kind() == "enhanced_for_statement" {
            let name = field_text(node, text, "name").unwrap_or_default();
            if is_lower_camel_case(name) {
                vec![]
            } else {
                let name_node = node.child_by_field_name("name").expect("name field");
                vec![RawFinding::at_node(
                    name_node,
                    format!("Local variable `{name}` should be lowerCamelCase."),
                )]
            }
        } else {
            check_declarators(node, text)
        }
    }
}
