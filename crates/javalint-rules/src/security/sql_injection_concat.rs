//! SQL built from parameter-derived concatenation is injectable.
//!
//! Borrowing FindBugs' source→sink idea (intra-procedural, syntax level):
//! the sink is `execute*` / `prepareStatement*`; the sources are the
//! enclosing method's parameters. A concatenation into a sink is reported
//! only when a parameter (or a local derived from one, including through
//! StringBuilder.append) flows into it — constant-only concatenations do
//! not fire, which keeps the rule low-noise.
//!
//! This is a heuristic, not full dataflow: interprocedural flows and
//! reflection are out of scope.

use std::collections::HashSet;

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};
use javalint_java::walk;
use tree_sitter::Node;

use crate::util::{arguments_of, child, identifiers_outside_strings, invoked_name};

const DOCS: &str = r#"
# sql-injection-concat

SQL statements must not be built by concatenating parameter-derived values
— user input becomes SQL syntax. Use PreparedStatement with `?` placeholders
and bound parameters.

javalint performs intra-procedural taint tracking: the sources are the
enclosing method's parameters, and values derived from them (assignments,
StringBuilder.append chains) taint the variables they flow into. A sink
call whose arguments reference a tainted value is reported. Concatenating
only constants is NOT reported (suppress with a justification comment if
you disagree).

Type-free approximation: interprocedural flows and reflection are out of
scope.

## Bad

```java
public Order find(Statement s, String id) throws Exception {   // id = source
    return map(s.executeQuery("SELECT * FROM o WHERE id='" + id + "'"));  // sink
}

public PreparedStatement build(Connection c, String table) {   // source
    StringBuilder sql = new StringBuilder("SELECT * FROM ");
    sql.append(table);                                          // taints sql
    return c.prepareStatement(sql.toString());                  // sink
}
```

## Good

```java
PreparedStatement ps = c.prepareStatement("SELECT * FROM o WHERE id = ?");
ps.setString(1, id);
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

/// Variable names tainted by the enclosing method's parameters: the
/// parameters themselves plus locals derived from them (declarations,
/// assignments, StringBuilder-style append chains), via fixpoint iteration.
fn tainted_names(method: Node<'_>, text: &str) -> HashSet<String> {
    let Some(body) = child(method, "block") else {
        return HashSet::new();
    };
    let mut tainted: HashSet<String> = HashSet::new();
    let mut flows: Vec<(String, String)> = Vec::new(); // (target, source text)
    let mut appends: Vec<(String, String)> = Vec::new(); // (receiver, args text)

    // Seeds: formal parameter names (last identifier of each parameter).
    if let Some(fp) = child(method, "formal_parameters") {
        let mut fp_cursor = fp.walk();
        for param in fp.children(&mut fp_cursor) {
            if param.kind() != "formal_parameter" && param.kind() != "spread_parameter" {
                continue;
            }
            let mut pc = param.walk();
            let mut last_ident = None;
            for c in param.children(&mut pc) {
                if c.kind() == "identifier" {
                    last_ident = Some(&text[c.byte_range()]);
                }
            }
            if let Some(name) = last_ident {
                tainted.insert(name.to_string());
            }
        }
    }

    // Collect candidate flows from the whole body.
    walk(body, &mut |n| match n.kind() {
        "variable_declarator" => {
            if let (Some(name), Some(value)) = (
                n.child_by_field_name("name"),
                n.child_by_field_name("value"),
            ) {
                flows.push((
                    text[name.byte_range()].to_string(),
                    text[value.byte_range()].to_string(),
                ));
            }
        }
        "assignment_expression" => {
            let mut c = n.walk();
            let children: Vec<_> = n.children(&mut c).collect();
            if children.len() >= 3 {
                flows.push((
                    text[children[0].byte_range()].to_string(),
                    text[children[2].byte_range()].to_string(),
                ));
            }
        }
        "method_invocation"
            if invoked_name(n, text) == Some("append") && arguments_of(n).is_some() =>
        {
            let Some(args) = arguments_of(n) else {
                return;
            };
            let invocation = &text[n.byte_range()];
            let args_text = text[args.byte_range()].to_string();
            let receiver = invocation[..invocation.len() - args_text.len()]
                .trim_end_matches(|c: char| c == '.' || c.is_whitespace());
            if !receiver.is_empty() {
                appends.push((receiver.to_string(), args_text));
            }
        }
        _ => {}
    });

    // Fixpoint propagation (bounded).
    for _ in 0..10 {
        let mut grew = false;
        for (target, source) in &flows {
            if !tainted.contains(target)
                && identifiers_outside_strings(source)
                    .iter()
                    .any(|i| tainted.contains(i))
            {
                tainted.insert(target.clone());
                grew = true;
            }
        }
        for (receiver, args) in &appends {
            if !tainted.contains(receiver)
                && identifiers_outside_strings(args)
                    .iter()
                    .any(|i| tainted.contains(i))
            {
                tainted.insert(receiver.clone());
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    tainted
}

fn enclosing_method_of<'tree>(node: Node<'tree>) -> Option<Node<'tree>> {
    let mut current = node.parent();
    while let Some(n) = current {
        if n.kind() == "method_declaration" || n.kind() == "constructor_declaration" {
            return Some(n);
        }
        current = n.parent();
    }
    None
}

pub struct SqlInjectionConcat;

impl Rule for SqlInjectionConcat {
    rule_meta!(
        "sql-injection-concat",
        Security,
        Error,
        "Parameter-derived SQL concatenation is injectable; use PreparedStatement.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_invocation"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("method_invocation node");
        let text = ctx.text();
        let Some(name) = invoked_name(node, text) else {
            return vec![];
        };
        if !SINKS.contains(&name) {
            return vec![];
        }
        let Some(args_node) = arguments_of(node) else {
            return vec![];
        };
        let Some(method) = enclosing_method_of(node) else {
            return vec![];
        };
        let tainted = tainted_names(method, text);
        let arg_text = &text[args_node.byte_range()];
        let flowing: Vec<String> = identifiers_outside_strings(arg_text)
            .into_iter()
            .filter(|i| tainted.contains(i))
            .collect();
        if flowing.is_empty() {
            return vec![];
        }
        let joined = flowing.join(", ");
        vec![RawFinding::at_node(
            node,
            format!(
                "Parameter-derived value(s) [{joined}] concatenated into SQL; use PreparedStatement with bound parameters."
            ),
        )]
    }
}
