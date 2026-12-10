//! String concatenation in loops must use StringBuilder.
//!
//! Alibaba manual 【推荐】: inside loops use StringBuilder.append instead
//! of string concatenation — each `+` creates a new String.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};
use javalint_java::walk;
use tree_sitter::Node;

const DOCS: &str = r#"
# string-concat-in-loop

Do not concatenate strings with `+` inside loops (Alibaba manual,
recommended); every `+` allocates a new String. Use StringBuilder.append.

javalint flags `+` expressions whose operand is a string literal — the
syntactically certain case of concatenation (type-free approximation).

## Bad

```java
String page = "";
for (Order o : orders) {
    page = page + o.render();   // O(n^2) allocations
}
```

## Good

```java
StringBuilder sb = new StringBuilder();
for (Order o : orders) {
    sb.append(o.render());
}
```
"#;

const LOOP_KINDS: &[&str] = &[
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
];

fn inside_loop(node: Node<'_>) -> bool {
    let mut current = node.parent();
    while let Some(n) = current {
        if LOOP_KINDS.contains(&n.kind()) {
            return true;
        }
        current = n.parent();
    }
    false
}

pub struct StringConcatInLoop;

impl Rule for StringConcatInLoop {
    rule_meta!(
        "string-concat-in-loop",
        Design,
        Warning,
        "Use StringBuilder instead of string concatenation in loops (Alibaba: recommended).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["binary_expression"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("binary_expression node");
        if !inside_loop(node) {
            return vec![];
        }
        let text = ctx.text();
        let mut cursor = node.walk();
        let has_string_literal = node
            .children(&mut cursor)
            .any(|c| c.kind() == "string_literal");
        if has_string_literal {
            vec![RawFinding::at_node(
                node,
                "String concatenation inside a loop; use StringBuilder.append instead.",
            )]
        } else {
            vec![]
        }
    }
}
