//! Collections should be initialized with an expected size.
//!
//! Alibaba manual 【推荐】: specify the initial capacity of collections to
//! avoid repeated resize-and-copy growth.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# collection-initial-size

Initialize collections with their expected size (Alibaba manual,
recommended). `new HashMap<>()` grows by repeated rehashing; a sized
constructor avoids it.

## Bad

```java
Map<String, Order> byId = new HashMap<>();
```

## Good

```java
Map<String, Order> byId = new HashMap<>(expectedCount * 4 / 3 + 1);
```
"#;

const COLLECTIONS: &[&str] = &[
    "ArrayList",
    "LinkedList",
    "HashMap",
    "LinkedHashMap",
    "HashSet",
    "LinkedHashSet",
    "TreeMap",
    "TreeSet",
    "Hashtable",
    "Vector",
    "StringBuilder",
    "StringBuffer",
];

pub struct CollectionInitialSize;

impl Rule for CollectionInitialSize {
    rule_meta!(
        "collection-initial-size",
        Design,
        Warning,
        "Initialize collections with an expected size (Alibaba: recommended).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["object_creation_expression"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("object_creation node");
        let mut cursor = node.walk();
        let mut type_name: Option<&str> = None;
        let mut no_args = false;
        for c in node.children(&mut cursor) {
            let is_type = c.kind() == "type_identifier"
                || c.kind() == "scoped_type_identifier"
                || c.kind() == "generic_type";
            if is_type {
                // Strip generics (`java.util.ArrayList<String>` -> `ArrayList`)
                // then take the last dot-segment.
                let name = &ctx.text()[c.byte_range()];
                let name = name.split('<').next().unwrap_or(name);
                type_name = Some(name.rsplit('.').next().unwrap_or(name));
            } else if c.kind() == "argument_list" {
                let mut ac = c.walk();
                no_args = !c.children(&mut ac).any(|a| a.is_named());
            }
        }
        match type_name {
            Some(simple) if COLLECTIONS.contains(&simple) && no_args => {
                vec![RawFinding::at_node(
                    node,
                    format!(
                        "`new {simple}()` without an initial size; pass the expected capacity."
                    ),
                )]
            }
            _ => vec![],
        }
    }
}
