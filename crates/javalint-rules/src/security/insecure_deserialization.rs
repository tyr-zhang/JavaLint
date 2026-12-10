//! Deserializing untrusted bytes executes attacker-chosen code paths.

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext};

const DOCS: &str = r#"
# insecure-deserialization

`ObjectInputStream.readObject()` reconstructs whatever class the byte
stream names — attacker-controlled input becomes a gadget-chain vector
(the InvokerTransformer class of exploits). Prefer JSON/protobuf with
schema validation; if Java serialization is unavoidable, validate with a
strict look-ahead filter (ObjectInputFilter).

Type-free approximation: javalint flags `readObject()` calls; custom
classes with an unrelated `readObject` method are rare — suppress with a
comment if that is you.

## Bad

```java
Order order = (Order) new ObjectInputStream(socket.getInputStream()).readObject();
```

## Good

```java
Order order = jsonMapper.readValue(bytes, Order.class);
```
"#;

pub struct InsecureDeserialization;

impl Rule for InsecureDeserialization {
    rule_meta!(
        "insecure-deserialization",
        Security,
        Error,
        "ObjectInputStream.readObject on untrusted input is an RCE vector.",
        DOCS,
    );

    fn pass(&self) -> Pass {
        Pass::Nodes(&["method_invocation"])
    }

    fn check(&self, ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        let node = ctx.node.expect("method_invocation node");
        let name = crate::util::invoked_name(node, ctx.text());
        if name == Some("readObject") {
            vec![RawFinding::at_node(
                node,
                "Deserializing with readObject() is unsafe for untrusted input; use a validated data format or ObjectInputFilter.",
            )]
        } else {
            vec![]
        }
    }
}
