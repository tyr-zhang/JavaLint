mod common;

use javalint_rules::unused;
use std::sync::Arc;

fn unused_rules() -> Vec<Arc<dyn javalint_core::Rule>> {
    unused::rules()
}

#[test]
fn unused_import() {
    common::expect_clean(
        unused_rules(),
        "import java.util.List;\n\nclass A {\n    List<String> xs;\n}\n",
    );
    let src = "import java.util.ArrayList;\nimport java.util.List;\n\nclass A {\n    List<String> xs;\n}\n";
    let v = common::run_rules(unused_rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "unused-import" && x.line == 1));
}

#[test]
fn unused_local_variable() {
    common::expect_clean(
        unused_rules(),
        "class A {\n    int m() {\n        int total = compute();\n        return total;\n    }\n    int compute() { return 1; }\n}\n",
    );
    let src = "class A {\n    int m() {\n        int total = compute();\n        return 0;\n    }\n    int compute() { return 1; }\n}\n";
    let v = common::run_rules(unused_rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "unused-local-variable" && x.line == 3));
}

#[test]
fn unused_private_field() {
    common::expect_clean(
        unused_rules(),
        "class Cache {\n    private int hitCount;\n    int hits() { return hitCount; }\n}\n",
    );
    // Usage before the declaration is still usage.
    common::expect_clean(
        unused_rules(),
        "class Cache {\n    int hits() { return hitCount; }\n    private int hitCount;\n}\n",
    );
    // Lombok-generated accessors count as usage.
    common::expect_clean(
        unused_rules(),
        "import lombok.Data;\n\n@Data\nclass Po {\n    private Long id;\n}\n",
    );
    common::expect_clean(
        unused_rules(),
        "class Po {\n    @Getter\n    private Long id;\n}\n",
    );
    let src = "class Cache {\n    private int legacySize;\n    int capacity() { return 16; }\n}\n";
    let v = common::run_rules(unused_rules(), src);
    assert!(v.iter().any(|x| x.rule_id == "unused-private-field"));
}

#[test]
fn unused_private_method() {
    common::expect_clean(
        unused_rules(),
        "class A {\n    public String render() { return format(); }\n    private String format() { return \"x\"; }\n}\n",
    );
    let src = "class A {\n    public String render() { return \"x\"; }\n    private String format() { return \"x\"; }\n}\n";
    let v = common::run_rules(unused_rules(), src);
    assert!(v.iter().any(|x| x.rule_id == "unused-private-method"));
}

#[test]
fn unused_private_nested_class() {
    common::expect_clean(
        unused_rules(),
        "class Parser {\n    private static class Helper { int x; }\n    Helper use() { return new Helper(); }\n}\n",
    );
    let src =
        "class Parser {\n    private static class Helper { int x; }\n    void parse() {}\n}\n";
    let v = common::run_rules(unused_rules(), src);
    assert!(v.iter().any(|x| x.rule_id == "unused-private-nested-class"));
}

#[test]
fn used_names_are_not_flagged() {
    // `total` used inside a nested lambda/string is still counted.
    common::expect_clean(
        unused_rules(),
        "class A {\n    int m() {\n        int total = 1;\n        Runnable r = () -> log(\"total=\" + total);\n        r.run();\n        return 0;\n    }\n    void log(String s) {}\n}\n",
    );
}
