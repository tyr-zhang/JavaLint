mod common;

use javalint_core::Presets;
use javalint_rules::{all_rules, errorprone, naming, presets, style};
use std::sync::Arc;

fn alibaba_rules() -> Vec<Arc<dyn javalint_core::Rule>> {
    let ids = presets().get("alibaba").expect("alibaba preset").clone();
    all_rules()
        .into_iter()
        .filter(|r| ids.contains(&r.meta().id))
        .collect()
}

#[test]
fn braces_required() {
    common::expect_clean(
        common::without(style::rules(), "class-javadoc-required"),
        "class A {\n    void m(int x) {\n        if (x > 0) {\n            a();\n        }\n        while (x > 0) {\n            x--;\n        }\n    }\n    void a() {}\n}\n",
    );
    let src = "class A {\n    void m(int x) {\n        if (x > 0) {\n            a();\n        }\n        while (x > 0) {\n            x--;\n        }\n        for (int i = 0; i < x; i++) b();\n    }\n    void a() {}\n    void b() {}\n}\n";
    let v = common::run_rules(
        common::without(style::rules(), "class-javadoc-required"),
        src,
    );
    assert!(
        v.iter()
            .any(|x| x.rule_id == "braces-required" && x.line == 9),
        "violations: {v:#?}"
    );
}

#[test]
fn comment_space() {
    common::expect_clean(
        common::without(style::rules(), "class-javadoc-required"),
        "class A {\n    // good comment\n    int x;\n}\n",
    );
    common::expect_clean(
        common::without(style::rules(), "class-javadoc-required"),
        "class A {\n    ////// divider\n    int x;\n}\n",
    );
    let src = "class A {\n    //no space\n    //   too many\n    int x;\n}\n";
    let v = common::run_rules(
        common::without(style::rules(), "class-javadoc-required"),
        src,
    );
    let ids: Vec<&str> = v.iter().map(|x| x.rule_id).collect();
    assert_eq!(ids, vec!["comment-space", "comment-space"]);
}

#[test]
fn long_suffix_uppercase() {
    common::expect_clean(
        common::without(style::rules(), "class-javadoc-required"),
        "class A {\n    long x = 2L;\n    long y = 0xFFL;\n}\n",
    );
    let src = "class A {\n    long x = 2l;\n}\n";
    let v = common::run_rules(
        common::without(style::rules(), "class-javadoc-required"),
        src,
    );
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
fn alibaba_preset_resolves() {
    let all = all_rules();
    let p: Presets = presets();
    let resolved = javalint_core::config::resolve(
        &["alibaba".to_string()],
        &[],
        &std::collections::BTreeMap::new(),
        &all,
        &p,
    )
    .unwrap();
    let expected = presets().get("alibaba").unwrap().len();
    assert_eq!(resolved.rules.len(), expected);
}

#[test]
fn alibaba_preset_flags_planted_violations() {
    // One source touching several Alibaba rules at once, checked via the preset.
    let src = "public class bad_name {\n    private boolean isSuccess;\n    void m(int x) {\n        if (x > 0)\n            x--;\n    }\n}\n";
    let v = common::run_rules(alibaba_rules(), src);
    let ids: Vec<&str> = v.iter().map(|x| x.rule_id).collect();
    assert!(ids.contains(&"class-name-pascal-case"));
    assert!(ids.contains(&"boolean-pojo-no-is-prefix"));
    assert!(ids.contains(&"braces-required"));
}

#[test]
fn thread_rules() {
    common::expect_clean(
        common::without(errorprone::rules(), "pojo-tostring-required"),
        "class A {\n    java.util.concurrent.ExecutorService pool = new java.util.concurrent.ThreadPoolExecutor(\n        2, 4, 60L, java.util.concurrent.TimeUnit.SECONDS,\n        new java.util.concurrent.ArrayBlockingQueue<>(100));\n}\n",
    );
    let src = "class A {\n    void m() {\n        java.util.concurrent.ExecutorService p = java.util.concurrent.Executors.newCachedThreadPool();\n        new Thread(() -> a()).start();\n    }\n    void a() {}\n}\n";
    let v = common::run_rules(
        common::without(errorprone::rules(), "pojo-tostring-required"),
        src,
    );
    assert!(v
        .iter()
        .any(|x| x.rule_id == "thread-pool-not-executors" && x.line == 3));
    assert!(v
        .iter()
        .any(|x| x.rule_id == "thread-create-directly" && x.line == 4));
}

#[test]
fn foreach_no_add_remove() {
    common::expect_clean(
        common::without(errorprone::rules(), "pojo-tostring-required"),
        "class A {\n    void m(java.util.List<String> xs) {\n        for (String x : xs) {\n            log(x);\n        }\n    }\n    void log(String s) {}\n}\n",
    );
    let src = "class A {\n    void m(java.util.List<String> xs) {\n        for (String x : xs) {\n            if (x.isEmpty()) {\n                xs.remove(x);\n            }\n        }\n    }\n}\n";
    let v = common::run_rules(
        common::without(errorprone::rules(), "pojo-tostring-required"),
        src,
    );
    assert!(v
        .iter()
        .any(|x| x.rule_id == "foreach-no-add-remove" && x.line == 5));
}

#[test]
fn string_concat_in_loop() {
    common::expect_clean(
        javalint_rules::design::rules(),
        "class A {\n    int m(java.util.List<Integer> xs) {\n        int total = 0;\n        for (int x : xs) {\n            total += x;\n        }\n        return total;\n    }\n}\n",
    );
    let src = "class A {\n    String m(java.util.List<String> xs) {\n        String page = \"\";\n        for (String x : xs) {\n            page = page + x + \",\";\n        }\n        return page;\n    }\n}\n";
    let v = common::run_rules(javalint_rules::design::rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "string-concat-in-loop" && x.line == 5));
}

#[test]
fn collection_initial_size() {
    common::expect_clean(
        javalint_rules::design::rules(),
        "class A {\n    java.util.Map<String, String> m(int n) {\n        return new java.util.HashMap<>(n * 2);\n    }\n}\n",
    );
    let src = "class A {\n    java.util.List<String> m() {\n        return new java.util.ArrayList<>();\n    }\n}\n";
    let v = common::run_rules(javalint_rules::design::rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "collection-initial-size" && x.line == 3));
}

#[test]
fn equals_constant_first() {
    common::expect_clean(
        common::without(errorprone::rules(), "pojo-tostring-required"),
        "class A {\n    void m(String input) {\n        if (\"Y\".equals(input)) {\n            a();\n        }\n    }\n    void a() {}\n}\n",
    );
    let src = "class A {\n    void m(String input) {\n        if (input.equals(\"Y\")) {\n            a();\n        }\n    }\n    void a() {}\n}\n";
    let v = common::run_rules(
        common::without(errorprone::rules(), "pojo-tostring-required"),
        src,
    );
    assert!(v
        .iter()
        .any(|x| x.rule_id == "equals-constant-first" && x.line == 3));
}

#[test]
fn class_javadoc_required() {
    let javadoc = "/**\n * Service.\n * @author a\n */\n";
    common::expect_clean(
        style::rules(),
        &format!("{}public class A {{\n}}\n", javadoc),
    );
    let v = common::run_rules(style::rules(), "public class A {\n}\n");
    assert!(v
        .iter()
        .any(|x| x.rule_id == "class-javadoc-required" && x.line == 1));
    // Javadoc without @author is still a violation.
    let v = common::run_rules(
        style::rules(),
        "/**\n * No author.\n */\npublic class A {\n}\n",
    );
    assert!(v.iter().any(|x| x.rule_id == "class-javadoc-required"));
}

#[test]
fn abstract_class_prefix() {
    common::expect_clean(
        common::without(naming::rules(), "class-javadoc-required"),
        "public abstract class AbstractOrderProcessor {}\npublic abstract class BaseHandler {}\n",
    );
    let src = "public abstract class OrderProcessor {}\n";
    let v = common::run_rules(naming::rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "abstract-class-prefix" && x.line == 1));
    // Non-abstract classes are exempt.
    common::expect_clean(
        common::without(naming::rules(), "class-javadoc-required"),
        "public class OrderProcessor {}\n",
    );
}

#[test]
fn exception_class_suffix() {
    common::expect_clean(
        common::without(naming::rules(), "class-javadoc-required"),
        "public class OrderNotFoundException extends RuntimeException {}\n",
    );
    let src = "public class OrderNotFound extends RuntimeException {}\n";
    let v = common::run_rules(naming::rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "exception-class-suffix" && x.line == 1));
    // Non-exception classes are exempt.
    common::expect_clean(
        common::without(naming::rules(), "class-javadoc-required"),
        "public class OrderNotFound extends Object {}\n",
    );
}

#[test]
fn pojo_tostring_required() {
    let lombok = "import lombok.Data;\n\n@Data\npublic class Order {\n    private String id;\n}\n";
    common::expect_clean(javalint_rules::errorprone::rules(), lombok);
    let good = "public class Order {\n    private String id;\n\n    @Override\n    public String toString() {\n        return id;\n    }\n}\n";
    common::expect_clean(
        common::without(
            javalint_rules::errorprone::rules(),
            "missing-override-annotation",
        ),
        good,
    );
    let src = "public class Order {\n    private String id;\n}\n";
    let v = common::run_rules(javalint_rules::errorprone::rules(), src);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "pojo-tostring-required" && x.line == 1));
}
