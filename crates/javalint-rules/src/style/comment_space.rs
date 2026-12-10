//! `//` comments must be followed by exactly one space.
//!
//! Alibaba manual 【强制】: exactly one space between the double slash and
//! the comment text.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# comment-space

Line comments must have exactly one space between `//` and the comment
text (Alibaba manual, mandatory).

## Bad

```java
//no space
//   too many spaces
```

## Good

```java
// exactly one space
```
"#;

pub struct CommentSpace;

impl Rule for CommentSpace {
    rule_meta!(
        "comment-space",
        Style,
        Error,
        "Line comments need exactly one space after // (Alibaba: mandatory).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["line_comment"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("line_comment node");
        let text = &ctx.text()[node.byte_range()];
        let body = text.trim_start_matches('/');
        // Slash dividers (`////`) and empty comments have no text to check.
        if body.is_empty() || body.starts_with('/') {
            return vec![];
        }
        let ok = body.starts_with(' ') && !body.starts_with("  ");
        if ok {
            vec![]
        } else {
            vec![RawFinding::at_node(
                node,
                "Exactly one space is required between // and the comment text.",
            )]
        }
    }
}
