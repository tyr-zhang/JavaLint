//! Hardcoded credentials are a leak waiting to happen.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# hardcoded-credential

Passwords, secrets, tokens, and API keys must never be hardcoded in source
(mirrors SpotBugs HARD_CODE_PASSWORD and every secret-scanning tool).
Credentials in source end up in VCS history, build artifacts, and crash
dumps; load them from configuration or a secret manager.

Checked names (case-insensitive, underscores ignored): `password`, `passwd`,
`pwd`, `secret`, `token`, `apikey`, `accesskey`, `secretkey`, `credential`.

## Bad

```java
private static final String DB_PASSWORD = "hunter2";
String apiKey = "sk-live-1234567890";
```

## Good

```java
String apiKey = System.getenv("PAYMENT_API_KEY");
```
"#;

const CREDENTIAL_WORDS: &[&str] = &[
    "password",
    "passwd",
    "pwd",
    "secret",
    "token",
    "apikey",
    "accesskey",
    "secretkey",
    "credential",
];

fn looks_like_credential(name: &str) -> bool {
    let normalized = name.replace(['_', '-'], "").to_lowercase();
    CREDENTIAL_WORDS.iter().any(|w| normalized.contains(w))
}

fn declarator_findings(node: tree_sitter::Node<'_>, text: &str) -> Vec<RawFinding> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .filter(|c| c.kind() == "variable_declarator")
        .filter_map(|d| {
            let name_node = d.child_by_field_name("name")?;
            let name = &text[name_node.byte_range()];
            if !looks_like_credential(name) {
                return None;
            }
            let value = d.child_by_field_name("value")?;
            if value.kind() == "string_literal" {
                Some(RawFinding::at_node(
                    name_node,
                    format!(
                        "`{name}` is initialized with a hardcoded string literal; load credentials from configuration."
                    ),
                ))
            } else {
                None
            }
        })
        .collect()
}

pub struct HardcodedCredential;

impl Rule for HardcodedCredential {
    rule_meta!(
        "hardcoded-credential",
        Security,
        Error,
        "Credentials must not be hardcoded as string literals.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["field_declaration", "local_variable_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        declarator_findings(ctx.node.expect("declaration node"), ctx.text())
    }
}
