mod common;

use javalint_rules::errorprone;
use std::sync::Arc;

fn errorprone_rules() -> Vec<Arc<dyn javalint_core::Rule>> {
    // Fixtures below predate pojo-tostring-required; drop it here.
    common::without(errorprone::rules(), "pojo-tostring-required")
}

#[test]
fn equals_without_hashcode() {
    common::expect_clean(
        errorprone_rules(),
        "class Point {\n    int x;\n    @Override public boolean equals(Object o) { return true; }\n    @Override public int hashCode() { return x; }\n}\n",
    );
    let src = "class Point {\n    public boolean equals(Object o) { return true; }\n}\n";
    let v = common::run_rules(errorprone_rules(), src);
    assert!(v.iter().any(|x| x.rule_id == "equals-without-hashcode"));
}

#[test]
fn switch_without_default() {
    common::expect_clean(
        errorprone_rules(),
        "class A {\n    int m(int x) {\n        switch (x) {\n            case 1: return 1;\n            default: return 0;\n        }\n    }\n}\n",
    );
    let src = "class A {\n    int m(int x) {\n        switch (x) {\n            case 1: return 1;\n            case 2: return 2;\n        }\n        return 0;\n    }\n}\n";
    let v = common::run_rules(errorprone_rules(), src);
    assert!(v.iter().any(|x| x.rule_id == "switch-without-default"));
}

#[test]
fn system_out_print() {
    common::expect_clean(
        errorprone_rules(),
        "class A {\n    void m() { log.info(\"x\"); }\n}\n",
    );
    let src = "class A {\n    void m() {\n        System.out.println(\"debug\");\n        System.err.println(\"bad\");\n    }\n}\n";
    let v = common::run_rules(errorprone_rules(), src);
    let ids: Vec<&str> = v.iter().map(|x| x.rule_id).collect();
    assert_eq!(ids, vec!["system-out-print", "system-out-print"]);
}

#[test]
fn missing_override_annotation() {
    common::expect_clean(
        errorprone_rules(),
        "class A {\n    @Override\n    public String toString() { return \"A\"; }\n}\n",
    );
    let src = "class A {\n    public String toString() { return \"A\"; }\n    public boolean equals(Object o) { return true; }\n    public int hashCode() { return 1; }\n}\n";
    let v = common::run_rules(errorprone_rules(), src);
    let ids: Vec<&str> = v.iter().map(|x| x.rule_id).collect();
    assert_eq!(
        ids,
        vec![
            "missing-override-annotation",
            "missing-override-annotation",
            "missing-override-annotation"
        ]
    );
}

#[test]
fn equals_overload_trap_is_flagged() {
    // `equals(PaymentService)` overloads instead of overriding — the classic trap.
    let src = "class Order {\n    public boolean equals(Order other) { return true; }\n    public int hashCode() { return 1; }\n}\n";
    let v = common::run_rules(errorprone::rules(), src);
    let msgs: Vec<String> = v
        .iter()
        .filter(|x| x.rule_id == "missing-override-annotation")
        .map(|x| x.message.clone())
        .collect();
    assert!(
        msgs.iter().any(|m| m.contains("overloads")),
        "expected an overload-trap message, got: {msgs:?}"
    );
}
