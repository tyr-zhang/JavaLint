//! MD5 / SHA-1 must not be used for security purposes.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# weak-hash

`MessageDigest.getInstance` with `MD5`, `MD4`, `SHA`, or `SHA-1` selects a
broken hash function (collisions are practical). Use SHA-256/SHA-3 for
integrity and bcrypt/scrypt/Argon2 for passwords. (SpotBugs: WEAK_MESSAGE_DIGEST.)

## Bad

```java
MessageDigest md = MessageDigest.getInstance("MD5");
```

## Good

```java
MessageDigest md = MessageDigest.getInstance("SHA-256");
```
"#;

const WEAK_HASHES: &[&str] = &["\"MD5\"", "\"MD4\"", "\"SHA\"", "\"SHA-1\"", "\"SHA1\""];

pub struct WeakHash;

impl Rule for WeakHash {
    rule_meta!(
        "weak-hash",
        Security,
        Error,
        "MD5/SHA-1 hashes are broken; use SHA-256 or stronger.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_invocation"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("method_invocation node");
        let text = ctx.text();
        let Some(name) = crate::util::invoked_name(node, text) else {
            return vec![];
        };
        if name != "getInstance" {
            return vec![];
        }
        let args = crate::util::arguments_of(node)
            .map(|a| &text[a.byte_range()])
            .unwrap_or("");
        if WEAK_HASHES.iter().any(|h| args.contains(h)) {
            vec![RawFinding::at_node(
                node,
                "Weak hash algorithm (MD5/SHA-1); use SHA-256 or a password-specific KDF.",
            )]
        } else {
            vec![]
        }
    }
}
