//! Thread pools must not be created via Executors.
//!
//! Alibaba manual 【强制】: Executors' factory methods allow unbounded
//! queue/growth configurations that can OOM a service under load; create
//! ThreadPoolExecutor with explicit parameters.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# thread-pool-not-executors

Do not create thread pools via `Executors.newFixedThreadPool` /
`newSingleThreadExecutor` / `newCachedThreadPool` (Alibaba manual,
mandatory): their hidden unbounded queue or thread-count settings can
exhaust memory or threads. Construct `ThreadPoolExecutor` with explicit
core/maximum pool sizes, queue capacity, and rejection policy.

## Bad

```java
ExecutorService pool = Executors.newFixedThreadPool(10);
```

## Good

```java
ExecutorService pool = new ThreadPoolExecutor(
    10, 20, 60L, TimeUnit.SECONDS,
    new ArrayBlockingQueue<>(1000),
    new ThreadPoolExecutor.CallerRunsPolicy());
```
"#;

pub struct ThreadPoolNotExecutors;

impl Rule for ThreadPoolNotExecutors {
    rule_meta!(
        "thread-pool-not-executors",
        Errorprone,
        Error,
        "Create ThreadPoolExecutor directly, not via Executors (Alibaba: mandatory).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_invocation"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("method_invocation node");
        let text = &ctx.text()[node.byte_range()];
        // Catches both `Executors.new...` and `java.util.concurrent.Executors.new...`.
        let is_executors =
            text.trim_start().starts_with("Executors.") || text.contains(".Executors.");
        if is_executors {
            vec![RawFinding::at_node(
                node,
                "Do not create thread pools via Executors; use ThreadPoolExecutor with explicit parameters.",
            )]
        } else {
            vec![]
        }
    }
}
