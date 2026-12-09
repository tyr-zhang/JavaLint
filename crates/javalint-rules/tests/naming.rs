mod common;

use javalint_rules::naming;
use std::sync::Arc;

fn naming_rules() -> Vec<Arc<dyn javalint_core::Rule>> {
    naming::rules()
}

#[test]
fn class_names() {
    common::expect_clean(
        naming_rules(),
        "public class OrderService {}\ninterface HttpClient {}\nrecord Point(int x) {}\nenum Color {}\n",
    );
    let src = "public class orderService {}\n";
    let v = common::run_rules(naming_rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "class-name-pascal-case" && x.line == 1));
}

#[test]
fn method_names() {
    common::expect_clean(
        naming_rules(),
        "class Repo {\n    Order loadOrder() { return null; }\n    Repo() {}\n}\n",
    );
    let src = "class Repo {\n    Order Load_Order() { return null; }\n}\n";
    let v = common::run_rules(naming_rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "method-name-camel-case" && x.line == 2));
}

#[test]
fn constant_names() {
    common::expect_clean(
        naming_rules(),
        "class Config {\n    static final int MAX_RETRIES = 3;\n    int count = 0;\n}\n",
    );
    let src = "class Config {\n    static final int maxRetries = 3;\n}\ninterface Limits {\n    int MaxSize = 100;\n}\n";
    let v = common::run_rules(naming_rules(), src);
    let ids: Vec<&str> = v.iter().map(|x| x.rule_id).collect();
    assert_eq!(
        ids,
        vec![
            "constant-name-upper-snake-case",
            "constant-name-upper-snake-case"
        ]
    );
}

#[test]
fn logger_constants_are_exempt() {
    common::expect_clean(
        naming_rules(),
        "class Config {\n    private static final Logger logger = LoggerFactory.getLogger(Config.class);\n    private static final long serialVersionUID = 1L;\n}\n",
    );
}

#[test]
fn local_variable_names() {
    common::expect_clean(
        naming_rules(),
        "class A {\n    void m() {\n        int orderCount = 0;\n        for (String item : items) {}\n    }\n}\n",
    );
    let src = "class A {\n    void m() {\n        int OrderCount = 0;\n    }\n}\n";
    let v = common::run_rules(naming_rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "variable-name-camel-case" && x.line == 3));
}

#[test]
fn package_names() {
    common::expect_clean(naming_rules(), "package com.acme.orders.util;\n");
    let src = "package com.acme.Orders.util;\n";
    let v = common::run_rules(naming_rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "package-name-lowercase" && x.line == 1));
}
