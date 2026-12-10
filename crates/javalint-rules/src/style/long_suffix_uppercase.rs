//! `long` literals must use an uppercase `L` suffix.
//!
//! Alibaba manual 【强制】: the lowercase `l` is easily mistaken for `1`.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# long-suffix-uppercase

Integer literals of type `long` must use an uppercase `L` suffix
(Alibaba manual, mandatory). Lowercase `l` is visually indistinguishable
from `1` in many fonts: `2l` reads as `21`.

## Bad

```java
long id = 2l;
```

## Good

```java
long id = 2L;
```
"#;

pub struct LongSuffixUppercase;

impl Rule for LongSuffixUppercase {
    rule_meta!(
        "long-suffix-uppercase",
        Style,
        Error,
        "long literals must use an uppercase L suffix (Alibaba: mandatory).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&[
            "decimal_integer_literal",
            "hex_integer_literal",
            "octal_integer_literal",
            "binary_integer_literal",
        ])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("integer literal node");
        let text = &ctx.text()[node.byte_range()];
        if text.ends_with('l') {
            vec![RawFinding::at_node(
                node,
                "long literal suffix must be uppercase `L`, not lowercase `l`.",
            )]
        } else {
            vec![]
        }
    }
}
