//! foreach loops must not add/remove elements of the iterated collection.
//!
//! Alibaba manual 【强制】: do not remove/add elements of a collection
//! inside foreach — it triggers ConcurrentModificationException. Use
//! Iterator.remove or removeIf.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};
use javalint_java::walk;

const DOCS: &str = r#"
# foreach-no-add-remove

Do not call `add` / `remove` / `clear` on the collection being iterated by
a foreach loop (Alibaba manual, mandatory): the iterator detects the
structural modification and throws ConcurrentModificationException.
Use `iterator.remove()` or `collection.removeIf(...)`.

## Bad

```java
for (Order order : orders) {
    if (order.isPaid()) {
        orders.remove(order);   // ConcurrentModificationException
    }
}
```

## Good

```java
orders.removeIf(Order::isPaid);
```
"#;

const MUTATING: &[&str] = &["add", "remove", "clear", "addAll", "removeAll", "removeIf"];

pub struct ForeachNoAddRemove;

impl Rule for ForeachNoAddRemove {
    rule_meta!(
        "foreach-no-add-remove",
        Errorprone,
        Error,
        "foreach must not add/remove elements of the iterated collection (Alibaba: mandatory).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["enhanced_for_statement"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("enhanced_for_statement node");
        let text = ctx.text();

        // The iterated expression is the named child right before `)`.
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();
        let mut iterable: Option<&str> = None;
        for pair in children.windows(2) {
            if pair[1].kind() == ")" && pair[0].is_named() {
                iterable = Some(&text[pair[0].byte_range()]);
            }
        }
        let Some(iterable) = iterable else {
            return vec![];
        };
        let Some(body) = node.child_by_field_name("body") else {
            return vec![];
        };

        let mut findings = Vec::new();
        walk(body, &mut |n| {
            if n.kind() != "method_invocation" {
                return;
            }
            let invocation = &text[n.byte_range()];
            let mut ic = n.walk();
            for c in n.children(&mut ic) {
                if c.kind() == "identifier" {
                    let name = &text[c.byte_range()];
                    if MUTATING.contains(&name) {
                        let prefix = format!("{}.", iterable);
                        if invocation.starts_with(prefix.trim_start()) {
                            findings.push(RawFinding::at_node(
                                n,
                                format!(
                                    "Do not call `{name}()` on `{iterable}` inside its own foreach loop."
                                ),
                            ));
                        }
                    }
                }
            }
        });
        findings
    }
}
