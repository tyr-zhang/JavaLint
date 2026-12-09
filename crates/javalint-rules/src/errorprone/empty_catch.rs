//! Reports empty catch blocks.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# empty-catch

Catches an exception and silently ignores it. Empty (or comment-only) catch
blocks hide failures: the exception disappears without a trace, making bugs
hard to diagnose.

## Bad

```java
try {
    process(order);
} catch (IOException e) {
}
```

## Good

Handle the exception meaningfully, or rethrow / wrap it:

```java
try {
    process(order);
} catch (IOException e) {
    throw new UncheckedIOException("failed to process order", e);
}
```

If ignoring is genuinely correct, say so with a comment AND a suppression:

```java
// javalint-disable-next-line empty-catch best-effort cleanup, nothing to do
try {
    cleanup();
} catch (IOException e) {
}
```
"#;

pub struct EmptyCatch;

impl Rule for EmptyCatch {
    rule_meta!(
        "empty-catch",
        Errorprone,
        Error,
        "Catch blocks must not be empty.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["catch_clause"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("catch_clause node");
        let mut cursor = node.walk();
        let Some(block) = node.children(&mut cursor).find(|c| c.kind() == "block") else {
            return vec![];
        };
        let mut block_cursor = block.walk();
        let has_content = block
            .children(&mut block_cursor)
            .filter(|c| c.is_named())
            .any(|c| !c.kind().contains("comment"));
        if has_content {
            vec![]
        } else {
            vec![RawFinding::at_node(
                block,
                "Empty catch block: handle the exception or rethrow it.",
            )]
        }
    }
}
