//! java.util.Random is predictable; security needs SecureRandom.
//!
//! SpotBugs: PREDICTABLE_RANDOM. Values from java.util.Random (and
//! Math.random) are reproducible from a small seed space — tokens, salts,
//! and IDs built from them are guessable.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# predictable-random

`new Random()` and `Math.random()` are predictable: with 48 bits of state
and time-derived seeds, their output is reproducible by an attacker. For
tokens, salts, and reset codes use `java.security.SecureRandom`. Using
them for non-security purposes (simulations, sampling) is fine — suppress
with a comment in that case.

## Bad

```java
String token = Long.toHexString(new Random().nextLong());
```

## Good

```java
String token = Long.toHexString(new SecureRandom().nextLong());
```
"#;

pub struct PredictableRandom;

impl Rule for PredictableRandom {
    rule_meta!(
        "predictable-random",
        Security,
        Warning,
        "java.util.Random is predictable; use SecureRandom for security values.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["object_creation_expression", "method_invocation"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("expression node");
        let text = &ctx.text()[node.byte_range()];
        let flagged = match node.kind() {
            "object_creation_expression" => {
                let stripped = text.trim_start().strip_prefix("new ").unwrap_or("");
                let type_part = stripped.split('(').next().unwrap_or("").trim();
                let simple = type_part.rsplit('.').next().unwrap_or(type_part);
                simple == "Random"
            }
            "method_invocation" => text.trim_start().starts_with("Math.random()"),
            _ => false,
        };
        if flagged {
            vec![RawFinding::at_node(
                node,
                "Predictable random source; use SecureRandom for security-sensitive values.",
            )]
        } else {
            vec![]
        }
    }
}
