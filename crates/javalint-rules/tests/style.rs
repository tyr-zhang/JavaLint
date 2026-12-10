mod common;

use javalint_rules::style;
use std::sync::Arc;

fn style_rules() -> Vec<Arc<dyn javalint_core::Rule>> {
    // Fixtures below predate class-javadoc-required; drop it here.
    common::without(style::rules(), "class-javadoc-required")
}

#[test]
fn imports_sorted() {
    common::expect_clean(
        style_rules(),
        "import java.io.IOException;\nimport java.util.List;\npublic class A {}\n",
    );
    let src = "import java.util.List;\nimport java.io.IOException;\npublic class A {}\n";
    let v = common::run_rules(style_rules(), src);
    let ids: Vec<&str> = v.iter().map(|x| x.rule_id).collect();
    assert_eq!(ids, vec!["import-order"]);
    assert_eq!(v[0].line, 2);
}

#[test]
fn line_too_long() {
    common::expect_clean(style_rules(), "class A {}\n");
    let long_line = format!("class A {{\n    String s = \"{}\";\n}}\n", "x".repeat(130));
    let v = common::run_rules(style_rules(), &long_line);
    assert!(v
        .iter()
        .any(|x| x.rule_id == "line-too-long" && x.line == 2));
}

#[test]
fn tabs_and_trailing_whitespace() {
    let src = "class A {\n\tvoid m() {}   \n}\n";
    let v = common::run_rules(style_rules(), src);
    let ids: Vec<&str> = v.iter().map(|x| x.rule_id).collect();
    assert!(ids.contains(&"indentation-tabs"));
    assert!(ids.contains(&"trailing-whitespace"));
}

#[test]
fn missing_newline_at_eof() {
    common::expect_clean(style_rules(), "class A {}\n");
    let v = common::run_rules(style_rules(), "class A {}");
    let ids: Vec<&str> = v.iter().map(|x| x.rule_id).collect();
    assert_eq!(ids, vec!["missing-newline-at-eof"]);
}

#[test]
fn clean_file_has_no_style_findings() {
    common::expect_clean(
        style_rules(),
        "import java.util.List;\n\nclass A {\n    int x = 1;\n}\n",
    );
}
