//! Import statements must be alphabetically ordered.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};
use javalint_java::walk;

const DOCS: &str = r#"
# import-order

Import statements must be sorted alphabetically by their full statement text
(`import` through `;`), case-sensitive. This gives one deterministic, easily
enforced convention.

## Bad

```java
import java.util.List;
import java.io.IOException;
```

## Good

```java
import java.io.IOException;
import java.util.List;
```
"#;

pub struct ImportOrder;

impl Rule for ImportOrder {
    rule_meta!(
        "import-order",
        Style,
        Warning,
        "Imports must be alphabetically ordered.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::File
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let text = ctx.text();
        let mut imports: Vec<(String, tree_sitter::Node<'_>)> = Vec::new();
        walk(ctx.tree.root_node(), &mut |node| {
            if node.kind() == "import_declaration" {
                imports.push((text[node.byte_range()].to_string(), node));
            }
        });

        let mut findings = Vec::new();
        for pair in imports.windows(2) {
            let (prev, cur) = (&pair[0].0, &pair[1].0);
            if prev > cur {
                findings.push(RawFinding::at_node(
                    pair[1].1,
                    format!("Import out of order: {cur} should come before {prev}."),
                ));
            }
        }
        findings
    }
}
