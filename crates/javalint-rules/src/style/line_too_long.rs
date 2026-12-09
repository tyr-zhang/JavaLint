//! Lines must not exceed a configurable maximum width.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# line-too-long

Lines longer than the limit (default 120 characters) are flagged, one
finding per line. Configure with the `max` option:

```toml
[rules.line-too-long]
max = 100
```

## Bad

```java
String s = "a very long line that goes on and on and on and on and on and on and on and on ...";
```

## Good

Wrap long expressions across lines.
"#;

pub struct LineTooLong;

impl Rule for LineTooLong {
    rule_meta!(
        "line-too-long",
        Style,
        Warning,
        "Lines must not exceed the maximum width (default 120).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::File
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let max = ctx.options().int("max", 120) as usize;
        let source = ctx.source;
        let mut findings = Vec::new();
        for line in 1..=source.line_count() {
            let range = source.line_range(line);
            let line_text = &source.text[range.clone()];
            if line_text.chars().count() > max {
                findings.push(RawFinding::new(
                    range,
                    format!(
                        "Line exceeds {} characters ({}).",
                        max,
                        line_text.chars().count()
                    ),
                ));
            }
        }
        findings
    }
}
