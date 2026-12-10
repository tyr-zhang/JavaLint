//! SQL built by string concatenation is injectable.
//!
//! Executes whose statement text is concatenated (`+`) allow user input to
//! become SQL syntax. Use PreparedStatement with bound parameters.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# sql-injection-concat

`execute*` / `prepareStatement` calls whose argument is concatenated with
`+` build SQL from fragments — the classic injection sink. Use
PreparedStatement with `?` placeholders and bound parameters.

Type-free approximation: javalint flags concatenation inside these calls;
a concatenation of two trusted constants is a false positive — suppress
with a justification comment in that case.

## Bad

```java
stmt.executeQuery("SELECT * FROM users WHERE id = " + userId);
```

## Good

```java
PreparedStatement ps = conn.prepareStatement(
    "SELECT * FROM users WHERE id = ?");
ps.setLong(1, userId);
```
"#;

const SINKS: &[&str] = &[
    "execute",
    "executeQuery",
    "executeUpdate",
    "executeLargeUpdate",
    "prepareStatement",
    "prepareCall",
];

pub struct SqlInjectionConcat;

impl Rule for SqlInjectionConcat {
    rule_meta!(
        "sql-injection-concat",
        Security,
        Error,
        "SQL built by concatenation is injectable; use PreparedStatement.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_invocation"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("method_invocation node");
        let text = &ctx.text()[node.byte_range()];
        let is_sink = SINKS.iter().any(|s| {
            let marker = format!(".{s}(");
            text.contains(&marker) || text.trim_start().starts_with(s)
        });
        if !is_sink {
            return vec![];
        }
        // An argument containing a `+` outside a string literal means
        // concatenation; a rough but low-noise heuristic.
        let Some(open) = text.find('(') else {
            return vec![];
        };
        let args = &text[open..];
        let mut concat_outside_string = false;
        let mut in_string = false;
        for c in args.chars() {
            match c {
                '"' => in_string = !in_string,
                '+' if !in_string => concat_outside_string = true,
                _ => {}
            }
        }
        if concat_outside_string {
            vec![RawFinding::at_node(
                node,
                "SQL built with string concatenation; use PreparedStatement with bound parameters.",
            )]
        } else {
            vec![]
        }
    }
}
