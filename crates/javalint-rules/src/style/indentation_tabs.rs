//! Indentation must use spaces, not tabs.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# indentation-tabs

Leading whitespace must not contain tab characters. Mixed tab/space
indentation renders differently across tools; javalint standardizes on
spaces.

## Bad

```java
class A {
→void m() {}   // leading tab
}
```

## Good

```java
class A {
    void m() {}   // four spaces
}
```
"#;

pub struct IndentationTabs;

impl Rule for IndentationTabs {
    rule_meta!(
        "indentation-tabs",
        Style,
        Warning,
        "Indentation must not use tab characters.",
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
            let indent_len = text.chars().take_while(|c| *c == ' ' || *c == '\t').count();
            if text[..indent_len].contains('\t') {
                findings.push(RawFinding::new(
                    range.start..range.start + indent_len,
                    "Indentation must use spaces, not tabs.",
                ));
            }
        }
        findings
    }
}
