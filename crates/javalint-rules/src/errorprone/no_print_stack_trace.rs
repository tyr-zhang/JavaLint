//! e.printStackTrace() must be replaced by logging.
//!
//! Alibaba manual 【强制】: exception output must go through the logging
//! framework; printStackTrace bypasses log levels and collection.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# no-print-stack-trace

Do not call `e.printStackTrace()`. The stack trace goes to stderr,
bypassing log levels, formats, and collection. Use the logging framework
with the exception as the last argument.

## Bad

```java
} catch (IOException e) {
    e.printStackTrace();
}
```

## Good

```java
} catch (IOException e) {
    log.error("failed to process order", e);
}
```
"#;

pub struct NoPrintStackTrace;

impl Rule for NoPrintStackTrace {
    rule_meta!(
        "no-print-stack-trace",
        Errorprone,
        Error,
        "Use logging instead of e.printStackTrace() (Alibaba: mandatory).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_invocation"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("method_invocation node");
        let text = &ctx.text()[node.byte_range()];
        if text.trim().ends_with(".printStackTrace()") {
            vec![RawFinding::at_node(
                node,
                "Log the exception through the logging framework instead of printStackTrace().",
            )]
        } else {
            vec![]
        }
    }
}
