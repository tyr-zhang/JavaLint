//! A type that overrides equals must also override hashCode.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

use crate::util::child;

fn method_names<'a>(node: tree_sitter::Node<'_>, text: &'a str) -> Vec<(&'a str, usize)> {
    let mut out = Vec::new();
    let mut cursor = node.walk();
    for m in node
        .children(&mut cursor)
        .filter(|c| c.kind() == "method_declaration")
    {
        if let Some(name) = m.child_by_field_name("name") {
            let params = m
                .child_by_field_name("parameters")
                .map(|p| {
                    let mut pc = p.walk();
                    p.children(&mut pc).filter(|c| c.is_named()).count()
                })
                .unwrap_or(0);
            out.push((&text[name.byte_range()], params));
        }
    }
    out
}

const DOCS: &str = r#"
# equals-without-hashcode

A class that overrides `equals(Object)` must also override `hashCode()`.
Equal objects must have equal hash codes, or the class misbehaves in
`HashMap`, `HashSet`, and `Hashtable`.

## Bad

```java
class Point {
    private final int x;
    @Override
    public boolean equals(Object o) { return o instanceof Point p && p.x == x; }
    // no hashCode!
}
```

## Good

Override both (or use a record, which generates both).
"#;

pub struct EqualsWithoutHashcode;

impl Rule for EqualsWithoutHashcode {
    rule_meta!(
        "equals-without-hashcode",
        Errorprone,
        Error,
        "Overriding equals requires overriding hashCode.",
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
        let methods = method_names(body, ctx.text());
        let has_equals = methods.iter().any(|(n, p)| *n == "equals" && *p == 1);
        let has_hashcode = methods.iter().any(|(n, p)| *n == "hashCode" && *p == 0);
        if has_equals && !has_hashcode {
            vec![RawFinding::at_node(
                node,
                "This class overrides equals but not hashCode; equal objects will have unequal hash codes.",
            )]
        } else {
            vec![]
        }
    }
}
