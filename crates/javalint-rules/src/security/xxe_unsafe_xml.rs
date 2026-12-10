//! XML parsers must disable external entities (XXE).

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# xxe-unsafe-xml

DocumentBuilderFactory / SAXParserFactory / XMLInputFactory instances that
do not disable external entities allow XXE: attacker-supplied XML reads
files, performs SSRF, or exfiltrates data through DOCTYPE entities. Call
`setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)`
(or equivalent factory settings) before parsing.

Type-free approximation: javalint checks that the enclosing method
mentions `setFeature`; a precise per-parser dataflow check is out of scope.

## Bad

```java
Document doc = DocumentBuilderFactory.newInstance()
    .newDocumentBuilder().parse(input);
```

## Good

```java
DocumentBuilderFactory f = DocumentBuilderFactory.newInstance();
f.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
Document doc = f.newDocumentBuilder().parse(input);
```
"#;

const PARSER_METHODS: &[&str] = &[
    "newDocumentBuilder",
    "newSAXParser",
    "newXMLStreamReader",
    "newTransformer",
];

pub struct XxeUnsafeXml;

impl Rule for XxeUnsafeXml {
    rule_meta!(
        "xxe-unsafe-xml",
        Security,
        Warning,
        "XML parsers must disable external entities (XXE).",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_invocation"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("method_invocation node");
        let text = &ctx.text()[node.byte_range()];
        let is_parser_call = PARSER_METHODS
            .iter()
            .any(|m| text.contains(&format!(".{m}(")));
        if !is_parser_call {
            return vec![];
        }
        // Look upward for the enclosing method; if the method never mentions
        // setFeature, treat the parser as unsafe.
        let mut current = node.parent();
        while let Some(n) = current {
            if n.kind() == "method_declaration" || n.kind() == "constructor_declaration" {
                let method_text = &ctx.text()[n.byte_range()];
                if method_text.contains("setFeature") || method_text.contains("setProperty") {
                    return vec![];
                }
                break;
            }
            current = n.parent();
        }
        vec![RawFinding::at_node(
            node,
            "XML parser created without disabling external entities (XXE risk); set disallow-doctype-decl.",
        )]
    }
}
