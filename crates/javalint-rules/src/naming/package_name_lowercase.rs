//! Package names must be all-lowercase segments.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

use crate::util::{child, is_lowercase_segment};

const DOCS: &str = r#"
# package-name-lowercase

Every dot-separated segment of a package declaration must be lowercase
(`com.acme.orders`). Underscores and digits are allowed but discouraged
by convention.

## Bad

```java
package com.acme.Orders;
package com.Acme.orders;
```

## Good

```java
package com.acme.orders;
```
"#;

pub struct PackageNameLowercase;

impl Rule for PackageNameLowercase {
    rule_meta!(
        "package-name-lowercase",
        Naming,
        Warning,
        "Package names must be all lowercase.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["package_declaration"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("package_declaration node");
        let pkg = child(node, "scoped_identifier").or_else(|| child(node, "identifier"));
        let Some(pkg) = pkg else {
            return vec![];
        };
        let name = &ctx.text()[pkg.byte_range()];
        let offenders: Vec<&str> = name
            .split('.')
            .filter(|seg| !is_lowercase_segment(seg))
            .collect();
        if offenders.is_empty() {
            vec![]
        } else {
            vec![RawFinding::at_node(
                pkg,
                format!(
                    "Package `{name}` must be all lowercase (offending: {}).",
                    offenders.join(", ")
                ),
            )]
        }
    }
}
