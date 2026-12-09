//! Files must end with a newline character.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# missing-newline-at-eof

Source files must end with exactly a newline (`\n`). POSIX tools, diffs, and
concatenation all behave better with a final newline.

## Bad

```java
public class A {}   // no trailing newline
```

## Good

```java
public class A {}
```
"#;

pub struct MissingNewlineAtEof;

impl Rule for MissingNewlineAtEof {
    rule_meta!(
        "missing-newline-at-eof",
        Style,
        Warning,
        "Files must end with a newline.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::File
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let text = ctx.text();
        if text.is_empty() || text.ends_with('\n') {
            vec![]
        } else {
            let last = text.len() - 1;
            vec![RawFinding::new(
                last..text.len(),
                "File does not end with a newline.",
            )]
        }
    }
}
