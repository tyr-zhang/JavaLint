//! DES / RC4 / Blowfish / ECB mode are broken encryption choices.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# weak-encryption

`Cipher.getInstance` with `DES`, `3DES/DESede`, `RC4`, `Blowfish`, or any
`ECB` mode uses weak or structurally unsafe encryption. Prefer AES-GCM
with random nonces. Note: `Cipher.getInstance("AES")` alone defaults to
ECB mode and is flagged too. (SpotBugs: DES_USAGE, ECB_MODE.)

## Bad

```java
Cipher c = Cipher.getInstance("DES");
Cipher c2 = Cipher.getInstance("AES/ECB/PKCS5Padding");
```

## Good

```java
Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
```
"#;

const WEAK_MARKERS: &[&str] = &["DES", "RC4", "Blowfish", "ECB"];

pub struct WeakEncryption;

impl Rule for WeakEncryption {
    rule_meta!(
        "weak-encryption",
        Security,
        Error,
        "DES/RC4/Blowfish/ECB are weak; use AES-GCM.",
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
        // The transformation is the first string literal in the arguments.
        let Some(args_node) = crate::util::arguments_of(node) else {
            return vec![];
        };
        let args = &text[args_node.byte_range()];
        let Some(open) = args.find('"') else {
            return vec![];
        };
        let Some(close) = args[open + 1..].find('"') else {
            return vec![];
        };
        let transformation = &args[open + 1..open + 1 + close];
        let weak = (transformation == "AES") // bare AES defaults to ECB
            || WEAK_MARKERS.iter().any(|m| transformation.contains(m));
        if weak {
            vec![RawFinding::at_node(
                node,
                format!(
                    "Weak encryption transformation `{transformation}`; use AES-GCM with random nonces."
                ),
            )]
        } else {
            vec![]
        }
    }
}
