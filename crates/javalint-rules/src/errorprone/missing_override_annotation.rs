//! equals/hashCode/toString implementations must carry @Override.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};
use tree_sitter::Node;

const DOCS: &str = r#"
# missing-override-annotation

Methods overriding `Object` methods (`equals`, `hashCode`, `toString`)
must be annotated `@Override`. The annotation turns accidental overloads
(wrong parameter type) into compile errors.

At the syntax level this rule checks these three known `Object` signatures;
other overridden methods cannot be identified without type resolution and
are exempt.

## Bad

```java
class Order {
    public boolean equals(Order other) { ... }   // overload, not override!
    public String tostring() { ... }
}
```

## Good

```java
class Order {
    @Override
    public boolean equals(Object other) { ... }
    @Override
    public String toString() { ... }
}
```
"#;

fn object_method_violation<'tree>(
    method: Node<'tree>,
    text: &str,
) -> Option<(Node<'tree>, String)> {
    let name = method.child_by_field_name("name")?;
    let name_text = &text[name.byte_range()];
    let params = method.child_by_field_name("parameters")?;
    let mut cursor = params.walk();
    let param_kinds: Vec<String> = params
        .children(&mut cursor)
        .filter(|c| c.is_named())
        .map(|c| c.kind().to_string())
        .collect();

    // A single-parameter `equals` without @Override is flagged regardless of
    // the parameter type: it is either a true Object override missing the
    // annotation, or an overload trap like `equals(Order)` that silently
    // never overrides anything. Both deserve a developer's attention.
    let is_object_method = match (name_text, param_kinds.as_slice()) {
        ("equals", [_formal_parameter]) => {
            let mut c = params.walk();
            let targets_object = params
                .children(&mut c)
                .find(|c| c.kind() == "formal_parameter")
                .map(|p| {
                    let t = &text[p.byte_range()];
                    t.contains("Object") && !t.contains("Objects.")
                })
                .unwrap_or(false);
            Some(targets_object)
        }
        ("hashCode", []) => Some(true),
        ("toString", []) => Some(true),
        _ => None,
    };
    let Some(is_object_method) = is_object_method else {
        return None;
    };

    let has_override = crate::util::child(method, "modifiers").is_some_and(|mods| {
        let mut mc = mods.walk();
        let mut found = false;
        for m in mods.children(&mut mc) {
            let ok = (m.kind() == "marker_annotation"
                && text[m.byte_range()].contains("@Override"))
                || (m.kind() == "annotation" && text[m.byte_range()].contains("Override"));
            if ok {
                found = true;
                break;
            }
        }
        found
    });
    if has_override {
        None
    } else if is_object_method {
        Some((
            name,
            format!("`{name_text}` overrides an Object method without @Override."),
        ))
    } else {
        Some((
            name,
            format!(
                "`{name_text}` overloads but does not override `Object.{name_text}` — \
likely a bug; annotate the Object signature with @Override or rename this method."
            ),
        ))
    }
}

pub struct MissingOverrideAnnotation;

impl Rule for MissingOverrideAnnotation {
    rule_meta!(
        "missing-override-annotation",
        Errorprone,
        Warning,
        "equals/hashCode/toString implementations must be annotated @Override.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("method_declaration node");
        object_method_violation(node, ctx.text())
            .map(|(n, msg)| vec![RawFinding::at_node(n, msg)])
            .unwrap_or_default()
    }
}
