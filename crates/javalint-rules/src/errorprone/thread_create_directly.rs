//! Threads must come from a pool, not `new Thread`.
//!
//! Alibaba manual 【强制】: thread resources must be provided by a thread
//! pool; creating threads directly has no reuse and no bound.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# thread-create-directly

Do not create threads with `new Thread(...)` (Alibaba manual, mandatory):
direct creation has no reuse, no bound, and no naming for diagnosis. Use a
ThreadPoolExecutor and pass a meaningful thread name via a ThreadFactory.

## Bad

```java
new Thread(() -> process(order)).start();
```

## Good

```java
executor.execute(() -> process(order));
```
"#;

pub struct ThreadCreateDirectly;

impl Rule for ThreadCreateDirectly {
    rule_meta!(
        "thread-create-directly",
        Errorprone,
        Error,
        "Threads must come from a pool, not new Thread (Alibaba: mandatory).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["object_creation_expression"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("object_creation node");
        let mut cursor = node.walk();
        for c in node.children(&mut cursor) {
            if c.kind() == "type_identifier" || c.kind() == "scoped_type_identifier" {
                let name = &ctx.text()[c.byte_range()];
                let simple = name.rsplit('.').next().unwrap_or(name);
                if simple == "Thread" {
                    return vec![RawFinding::at_node(
                        node,
                        "Do not create threads directly; submit to a thread pool instead.",
                    )];
                }
            }
        }
        vec![]
    }
}
