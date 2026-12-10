mod common;

use std::path::PathBuf;
use std::sync::Arc;

use javalint_core::{config, Category, Rule};
use javalint_rules::{all_rules, load_custom_rules, presets};

fn temp_rules_dir(tag: &str, content: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("javalint-custom-test-{tag}"));
    std::fs::create_dir_all(&dir).expect("create temp rules dir");
    std::fs::write(dir.join("team.toml"), content).expect("write custom rule");
    dir
}

fn run_with_custom(
    custom: Vec<Arc<dyn Rule>>,
    select: &[&str],
    src: &str,
) -> Vec<javalint_core::Violation> {
    let source = javalint_java::SourceFile::new(PathBuf::from("T.java"), src.to_string());
    let parsed = javalint_java::parse(&source);
    let all = {
        let mut all = all_rules();
        all.extend(custom.clone());
        all
    };
    let select: Vec<String> = select.iter().map(|s| s.to_string()).collect();
    let resolved = config::resolve(
        &select,
        &[],
        &std::collections::BTreeMap::new(),
        &all,
        &presets(),
        &custom,
    )
    .unwrap();
    let settings = config::settings_map(&resolved);
    let engine = javalint_core::Engine::new(all);
    engine.run(&source, &parsed, &settings)
}

#[test]
fn custom_rule_loads_fires_and_carries_metadata() {
    let dir = temp_rules_dir(
        "basic",
        r#"
[[rule]]
id = "no-runtime-exec"
severity = "error"
pattern = 'Runtime\.getRuntime\(\)\.exec'
message = "禁止直接执行外部命令"
"#,
    );
    let custom = load_custom_rules(&dir).unwrap();
    assert_eq!(custom.len(), 1);
    let rule = &custom[0];
    assert_eq!(rule.meta().id, "no-runtime-exec");
    assert_eq!(rule.meta().category, Category::Custom);
    assert_eq!(rule.meta().default_severity, javalint_core::Severity::Error);

    let src = "class A {\n    void m() {\n        Runtime.getRuntime().exec(\"x\");\n    }\n}\n";
    let v = common::run_rules(custom.clone(), src);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].rule_id, "no-runtime-exec");
    assert_eq!(v[0].line, 3);
    assert_eq!(v[0].message, "禁止直接执行外部命令");

    // Always-on: fires even when select is a preset that does not name it.
    let v = run_with_custom(custom, &["checkstyle"], src);
    assert!(v.iter().any(|x| x.rule_id == "no-runtime-exec"));
}

#[test]
fn empty_and_comment_only_files_are_skipped() {
    let dir = temp_rules_dir("empty", "# just a comment, no [[rule]] yet\n");
    assert!(load_custom_rules(&dir).unwrap().is_empty());
}

#[test]
fn invalid_regex_is_a_load_error() {
    let dir = temp_rules_dir(
        "broken",
        "[[rule]]\nid = \"oops\"\nseverity = \"error\"\npattern = \"([unclosed\"\n",
    );
    assert!(load_custom_rules(&dir).is_err());
}

#[test]
fn custom_rules_respect_ignore_and_off() {
    let dir = temp_rules_dir(
        "ignore",
        "[[rule]]\nid = \"no-magic\"\nseverity = \"warning\"\npattern = \"magic\"\n",
    );
    let custom = load_custom_rules(&dir).unwrap();

    // ignore by id
    let resolved = config::resolve(
        &["checkstyle".to_string()],
        &["no-magic".to_string()],
        &std::collections::BTreeMap::new(),
        &all_rules(),
        &presets(),
        &custom,
    )
    .unwrap();
    assert!(!resolved.rules.contains_key("no-magic"));

    // override to off
    let mut overrides = std::collections::BTreeMap::new();
    overrides.insert(
        "no-magic".to_string(),
        javalint_core::RuleEntry {
            severity: Some("off".to_string()),
            options: Default::default(),
        },
    );
    let resolved = config::resolve(
        &["checkstyle".to_string()],
        &[],
        &overrides,
        &all_rules(),
        &presets(),
        &custom,
    )
    .unwrap();
    assert!(!resolved.rules.contains_key("no-magic"));
}
