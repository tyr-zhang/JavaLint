//! System.out/err.print* must not be used; log instead.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# system-out-print

`System.out.print*` and `System.err.print*` calls bypass logging
configuration, levels, and structured output. Use SLF4J/your logging
framework instead.

## Bad

```java
System.out.println("processed " + count);
System.err.println("failed");
```

## Good

```java
log.info("processed {}", count);
log.error("failed", ex);
```
"#;

pub struct SystemOutPrint;

impl Rule for SystemOutPrint {
    rule_meta!(
        "system-out-print",
        Errorprone,
        Warning,
        "Use a logger instead of System.out/err.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_invocation"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("method_invocation node");
        let text = &ctx.text()[node.byte_range()];
        let flagged = [
            "System.out.print",
            "System.out.println",
            "System.out.printf",
        ]
        .iter()
        .chain(
            [
                "System.err.print",
                "System.err.println",
                "System.err.printf",
            ]
            .iter(),
        )
        .any(|prefix| text.starts_with(prefix));
        if flagged {
            vec![RawFinding::at_node(
                node,
                "Use a logger instead of System.out/err.",
            )]
        } else {
            vec![]
        }
    }
}
