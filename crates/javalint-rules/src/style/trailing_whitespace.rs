//! Lines must not end with trailing whitespace.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# trailing-whitespace

No line may end with spaces or tabs before the newline. Trailing whitespace
creates diff noise and is invisible in review.

## Bad

```java
int x = 1;␠␠
```

## Good

```java
int x = 1;
```
"#;

pub struct TrailingWhitespace;

impl Rule for TrailingWhitespace {
    rule_meta!(
        "trailing-whitespace",
        Style,
        Warning,
        "Lines must not end with whitespace.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::File
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let source = ctx.source;
        let mut findings = Vec::new();
        for line in 1..=source.line_count() {
            let range = source.line_range(line);
            let text = &source.text[range.clone()];
            let trailing = text
                .chars()
                .rev()
                .take_while(|c| *c == ' ' || *c == '\t')
                .count();
            if trailing > 0 {
                let byte_trailing = text
                    .bytes()
                    .rev()
                    .take_while(|b| *b == b' ' || *b == b'\t')
                    .count();
                findings.push(RawFinding::new(
                    range.end - byte_trailing..range.end,
                    "Trailing whitespace.",
                ));
            }
        }
        findings
    }
}
