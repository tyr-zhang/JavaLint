mod common;

use javalint_rules::design;
use std::sync::Arc;

fn design_rules() -> Vec<Arc<dyn javalint_core::Rule>> {
    design::rules()
}

fn long_method(lines: usize) -> String {
    let mut body = String::from("class A {\n    void m() {\n");
    for _ in 0..lines {
        body.push_str("        int x = 1;\n");
    }
    body.push_str("    }\n}\n");
    body
}

#[test]
fn method_too_long() {
    common::expect_clean(design_rules(), &long_method(3));
    let v = common::run_rules(design_rules(), &long_method(120));
    assert!(v.iter().any(|x| x.rule_id == "method-too-long"));
}

#[test]
fn class_too_long() {
    common::expect_clean(design_rules(), &long_method(3));
    let v = common::run_rules(design_rules(), &long_method(250));
    assert!(v.iter().any(|x| x.rule_id == "class-too-long"));
}

#[test]
fn too_many_parameters() {
    common::expect_clean(
        design_rules(),
        "class A {\n    void m(int a, int b, int c, int d, int e, int f, int g) {}\n}\n",
    );
    let src =
        "class A {\n    void m(int a, int b, int c, int d, int e, int f, int g, int h) {}\n}\n";
    let v = common::run_rules(design_rules(), src);
    assert!(v.iter().any(|x| x.rule_id == "too-many-parameters"));
}

#[test]
fn cyclomatic_complexity() {
    common::expect_clean(
        design_rules(),
        "class A {\n    void m(int x) {\n        if (x > 0) { a(); } else { b(); }\n    }\n}\n",
    );
    // 12 ifs -> complexity 13 > 10
    let mut src = String::from("class A {\n    void m(int x) {\n");
    for _ in 0..12 {
        src.push_str("        if (x > 0) { x = x - 1; }\n");
    }
    src.push_str("    }\n}\n");
    let v = common::run_rules(design_rules(), &src);
    assert!(v.iter().any(|x| x.rule_id == "cyclomatic-complexity"));
}

#[test]
fn deep_nesting() {
    common::expect_clean(
        design_rules(),
        "class A {\n    void m(int x) {\n        if (x > 0) {\n            if (x > 1) {\n                if (x > 2) {\n                    if (x > 3) { x = 0; }\n                }\n            }\n        }\n    }\n}\n",
    );
    let src = "class A {\n    void m(int x) {\n        if (x > 0) {\n            if (x > 1) {\n                if (x > 2) {\n                    if (x > 3) {\n                        if (x > 4) { x = 0; }\n                    }\n                }\n            }\n        }\n    }\n}\n";
    let v = common::run_rules(design_rules(), src);
    assert!(v.iter().any(|x| x.rule_id == "deep-nesting"));
}
