mod common;

use javalint_core::Presets;
use javalint_rules::{all_rules, errorprone, naming, presets, style};
use std::sync::Arc;

fn preset_rules() -> Vec<Arc<dyn javalint_core::Rule>> {
    let ids = presets().get("checkstyle").expect("alibaba preset").clone();
    all_rules()
        .into_iter()
        .filter(|r| ids.contains(&r.meta().id))
        .collect()
}

#[test]
fn braces_required() {
    common::expect_clean(
        style::rules(),
        "class A {\n    void m(int x) {\n        if (x > 0) {\n            a();\n        }\n        while (x > 0) {\n            x--;\n        }\n    }\n    void a() {}\n}\n",
    );
    let src = "class A {\n    void m(int x) {\n        if (x > 0) {\n            a();\n        }\n        while (x > 0) {\n            x--;\n        }\n        for (int i = 0; i < x; i++) b();\n    }\n    void a() {}\n    void b() {}\n}\n";
    let v = common::run_rules(style::rules(), src);
    assert!(
        v.iter()
            .any(|x| x.rule_id == "braces-required" && x.line == 9),
        "violations: {v:#?}"
    );
}

#[test]
fn long_suffix_uppercase() {
    common::expect_clean(
        style::rules(),
        "class A {\n    long x = 2L;\n    long y = 0xFFL;\n}\n",
    );
    let src = "class A {\n    long x = 2l;\n}\n";
    let v = common::run_rules(style::rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "long-suffix-uppercase" && x.line == 2));
}

#[test]
fn no_catch_runtime_exception() {
    common::expect_clean(
        common::without(errorprone::rules(), "pojo-tostring-required"),
        "class A {\n    void m() {\n        try {\n            a();\n        } catch (java.io.IOException e) {\n            log();\n        }\n    }\n    void a() {}\n    void log() {}\n}\n",
    );
    let src = "class A {\n    void m() {\n        try {\n            a();\n        } catch (NullPointerException e) {\n            log();\n        }\n    }\n    void a() {}\n    void log() {}\n}\n";
    let v = common::run_rules(
        common::without(errorprone::rules(), "pojo-tostring-required"),
        src,
    );
    assert!(v
        .iter()
        .any(|x| x.rule_id == "no-catch-runtime-exception" && x.line == 5));
}

#[test]
fn throw_generic_exception() {
    common::expect_clean(
        common::without(errorprone::rules(), "pojo-tostring-required"),
        "class A {\n    void m() {\n        throw new IllegalStateException(\"x\");\n    }\n}\n",
    );
    let src = "class A {\n    void m(String id) {\n        if (id == null) {\n            throw new RuntimeException(\"no id\");\n        }\n    }\n}\n";
    let v = common::run_rules(
        common::without(errorprone::rules(), "pojo-tostring-required"),
        src,
    );
    assert!(v
        .iter()
        .any(|x| x.rule_id == "throw-generic-exception" && x.line == 4));
}

#[test]
fn no_print_stack_trace() {
    common::expect_clean(
        common::without(errorprone::rules(), "pojo-tostring-required"),
        "class A {\n    void m() {\n        try {\n            a();\n        } catch (java.io.IOException e) {\n            log.error(\"x\", e);\n        }\n    }\n    void a() {}\n}\n",
    );
    let src = "class A {\n    void m() {\n        try {\n            a();\n        } catch (java.io.IOException e) {\n            e.printStackTrace();\n        }\n    }\n    void a() {}\n}\n";
    let v = common::run_rules(
        common::without(errorprone::rules(), "pojo-tostring-required"),
        src,
    );
    assert!(v.iter().any(|x| x.rule_id == "no-print-stack-trace"));
}

#[test]
fn boolean_pojo_no_is_prefix() {
    common::expect_clean(
        naming::rules(),
        "class A {\n    private boolean success;\n    private Boolean deleted;\n}\n",
    );
    let src = "class A {\n    private boolean isSuccess;\n    private Boolean isDeleted;\n}\n";
    let v = common::run_rules(naming::rules(), src);
    let ids: Vec<&str> = v.iter().map(|x| x.rule_id).collect();
    assert_eq!(
        ids,
        vec!["boolean-pojo-no-is-prefix", "boolean-pojo-no-is-prefix"]
    );
}

#[test]
fn checkstyle_preset_resolves() {
    let all = all_rules();
    let p: Presets = presets();
    let resolved = javalint_core::config::resolve(
        &["checkstyle".to_string()],
        &[],
        &std::collections::BTreeMap::new(),
        &all,
        &p,
        &[],
        &[],
    )
    .unwrap();
    let expected = presets().get("checkstyle").unwrap().len();
    assert_eq!(resolved.rules.len(), expected);
}

#[test]
fn checkstyle_preset_flags_planted_violations() {
    // Quality-impact fixture: swallowed exception, debug print, dead field.
    let src = "public class OrderService {\n    private int unusedCount;\n\n    void pay(String id) {\n        try {\n            charge(id);\n        } catch (Exception e) {\n        }\n        System.out.println(\"paid\");\n    }\n\n    void charge(String id) {}\n}\n";
    let v = common::run_rules(preset_rules(), src);
    let ids: Vec<&str> = v.iter().map(|x| x.rule_id).collect();
    assert!(ids.contains(&"empty-catch"), "ids: {ids:?}");
    assert!(ids.contains(&"system-out-print"));
    assert!(ids.contains(&"unused-private-field"));
    // Noise rules (naming/style) must NOT be in the quality preset.
    assert!(!ids.contains(&"class-name-pascal-case"));
}
