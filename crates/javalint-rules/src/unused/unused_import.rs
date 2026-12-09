//! Imported types that are never referenced must be removed.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};
use javalint_java::walk;

const DOCS: &str = r#"
# unused-import

Imports whose type or member is never referenced in the file are dead code
and obscure where types come from. Wildcard imports (`.*`) are exempt from
this check.

## Bad

```java
import java.util.ArrayList;   // never used
import java.util.List;

public class A {
    List<String> xs;
}
```

## Good

```java
import java.util.List;

public class A {
    List<String> xs;
}
```
"#;

pub struct UnusedImport;

impl Rule for UnusedImport {
    rule_meta!(
        "unused-import",
        Unused,
        Warning,
        "Imports that are never referenced must be removed.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::File
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let text = ctx.text();
        let mut imports: Vec<tree_sitter::Node<'_>> = Vec::new();
        walk(ctx.tree.root_node(), &mut |n| {
            if n.kind() == "import_declaration" {
                imports.push(n);
            }
        });
        let Some(last_import_end) = imports.last().map(|i| i.end_byte()) else {
            return vec![];
        };

        let mut findings = Vec::new();
        for import in &imports {
            let stmt = &text[import.byte_range()];
            // Take the last dot-segment before any trailing `;`.
            let target = stmt
                .trim_end_matches(';')
                .rsplit('.')
                .next()
                .unwrap_or("")
                .trim();
            if target.is_empty() || target == "*" || target == "static" {
                continue; // wildcard (and static-wildcard) imports: exempt
            }
            // For static imports the last segment is the member name.
            let occurrences = crate::util::word_occurrences_after(text, last_import_end, target);
            if occurrences == 0 {
                findings.push(RawFinding::at_node(
                    *import,
                    format!("Unused import: `{target}` is never referenced."),
                ));
            }
        }
        findings
    }
}
