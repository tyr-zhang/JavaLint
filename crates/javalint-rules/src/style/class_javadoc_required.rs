//! Every class must have Javadoc with @author.
//!
//! Alibaba manual 【强制】: classes must carry Javadoc including an
//! `@author` tag identifying the responsible author.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};
use tree_sitter::Node;

const DOCS: &str = r#"
# class-javadoc-required

Every class, interface, enum, and annotation declaration must carry Javadoc
with an `@author` tag (Alibaba manual, mandatory). The author tag makes
ownership explicit for code review and archaeology.

## Bad

```java
public class OrderService {   // no javadoc
}
```

## Good

```java
/**
 * Order lifecycle handling for the checkout flow.
 * @author zhang.san
 */
public class OrderService {
}
```
"#;

pub struct ClassJavadocRequired;

impl Rule for ClassJavadocRequired {
    rule_meta!(
        "class-javadoc-required",
        Style,
        Error,
        "Classes need Javadoc with @author (Alibaba: mandatory).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&[
            "class_declaration",
            "interface_declaration",
            "enum_declaration",
        ])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("declaration node");
        // Walk backwards through preceding siblings looking for a Javadoc
        // block; stop at the first non-comment node.
        let mut prev = node.prev_sibling();
        while let Some(sibling) = prev {
            if sibling.kind() == "line_comment" {
                prev = sibling.prev_sibling();
                continue;
            }
            if sibling.kind() == "block_comment" {
                let text = &ctx.text()[sibling.byte_range()];
                let trimmed = text.trim_start();
                if trimmed.starts_with("/**") {
                    if trimmed.contains("@author") {
                        return vec![];
                    }
                    return vec![RawFinding::at_node(
                        node,
                        "Javadoc must include an @author tag.",
                    )];
                }
                return vec![RawFinding::at_node(
                    node,
                    "Class declarations need Javadoc with an @author tag.",
                )];
            }
            break;
        }
        vec![RawFinding::at_node(
            node,
            "Class declarations need Javadoc with an @author tag.",
        )]
    }
}
