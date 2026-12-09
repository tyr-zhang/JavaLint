//! Constants (static final fields, interface fields) must be UPPER_SNAKE_CASE.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};
use tree_sitter::Node;

use crate::util::{child, is_upper_snake_case};

fn is_constant_field(node: Node<'_>) -> bool {
    if node.kind() == "constant_declaration" {
        // Interface constants: implicitly static and final.
        return true;
    }
    // Explicit `static final` in a class body. Note: `modifiers` is a child
    // node here, but not a named field on `field_declaration` in the grammar.
    crate::util::child(node, "modifiers").is_some_and(|mods| {
        let mut cursor = mods.walk();
        let kinds: Vec<&str> = mods.children(&mut cursor).map(|c| c.kind()).collect();
        kinds.contains(&"static") && kinds.contains(&"final")
    })
}

fn declarator_names<'tree>(node: Node<'tree>) -> Vec<Node<'tree>> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .filter(|c| c.kind() == "variable_declarator")
        .collect()
}

const DOCS: &str = r#"
# constant-name-upper-snake-case

Constants (`static final` fields, and all interface fields) must be
UPPER_SNAKE_CASE (`MAX_RETRIES`).

Two conventions are exempt by default, matching Checkstyle's default
`ConstantName` pattern: logger names (`log`, `logger`) and
`serialVersionUID`. Configure additional exemptions:

```toml
[rules.constant-name-upper-snake-case]
allow-names = ["log", "logger", "serialVersionUID", "UTF_8"]
```

## Bad

```java
static final int maxRetries = 3;
static final int MaxSize = 100;
```

## Good

```java
static final int MAX_RETRIES = 3;
private static final Logger logger = LoggerFactory.getLogger(Config.class);
```
"#;

pub struct ConstantNameUpperSnake;

impl Rule for ConstantNameUpperSnake {
    rule_meta!(
        "constant-name-upper-snake-case",
        Naming,
        Warning,
        "Constants must be UPPER_SNAKE_CASE.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["field_declaration", "constant_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("field/constant declaration node");
        if !is_constant_field(node) {
            return vec![];
        }
        let allowed = ctx
            .options()
            .string_list("allow-names", "log,logger,serialVersionUID");
        let text = ctx.text();
        declarator_names(node)
            .iter()
            .filter_map(|d| child(*d, "identifier").map(|id| (id, d)))
            .filter_map(|(id, d)| {
                let name = &text[id.byte_range()];
                if is_upper_snake_case(name) || allowed.iter().any(|a| a == name) {
                    None
                } else {
                    Some(RawFinding::at_node(
                        *d,
                        format!("Constant `{name}` should be UPPER_SNAKE_CASE."),
                    ))
                }
            })
            .collect()
    }
}
