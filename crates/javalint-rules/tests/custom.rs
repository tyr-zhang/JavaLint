mod common;

use std::path::PathBuf;
use std::sync::Arc;

use javalint_core::{config, Category, Rule};
use javalint_rules::{all_rules, load_rules_dir, presets};

fn temp_rules_dir(tag: &str, content: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("javalint-custom-test-{tag}"));
    std::fs::create_dir_all(&dir).expect("create temp rules dir");
    std::fs::write(dir.join("team.toml"), content).expect("write custom rule");
    dir
}

fn run_with_custom(
    custom: Vec<Arc<dyn Rule>>,
    manifest: &[javalint_core::ManifestEntry],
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
        manifest,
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
    let loaded = load_rules_dir(&dir).unwrap();
    assert_eq!(loaded.rules.len(), 1);
    assert!(loaded.manifest.is_empty());
    let rule = &loaded.rules[0];
    assert_eq!(rule.meta().id, "no-runtime-exec");
    assert_eq!(rule.meta().category, Category::Custom);
    assert_eq!(rule.meta().default_severity, javalint_core::Severity::Error);

    let src = "class A {\n    void m() {\n        Runtime.getRuntime().exec(\"x\");\n    }\n}\n";
    let v = common::run_rules(loaded.rules.clone(), src);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].rule_id, "no-runtime-exec");
    assert_eq!(v[0].line, 3);
    assert_eq!(v[0].message, "禁止直接执行外部命令");

    // Always-on: fires even when select is a preset that does not name it.
    let v = run_with_custom(loaded.rules, &loaded.manifest, &["checkstyle"], src);
    assert!(v.iter().any(|x| x.rule_id == "no-runtime-exec"));
}

#[test]
fn empty_and_comment_only_files_are_skipped() {
    let dir = temp_rules_dir("empty", "# just a comment, no [[rule]] yet\n");
    let loaded = load_rules_dir(&dir).unwrap();
    assert!(loaded.rules.is_empty() && loaded.manifest.is_empty());
}

#[test]
fn invalid_regex_is_a_load_error() {
    let dir = temp_rules_dir(
        "broken",
        "[[rule]]\nid = \"oops\"\nseverity = \"error\"\npattern = \"([unclosed\"\n",
    );
    assert!(load_rules_dir(&dir).is_err());
}

#[test]
fn custom_rules_respect_ignore_and_off() {
    // Manifest entry without a pattern: enables the built-in rule.
    let dir = temp_rules_dir(
        "ignore",
        "[[rule]]\nid = \"empty-catch\"\nseverity = \"warning\"\n",
    );
    let loaded = load_rules_dir(&dir).unwrap();
    assert!(loaded.rules.is_empty() && loaded.manifest.len() == 1);
    assert_eq!(loaded.manifest[0].id, "empty-catch");

    // Manifest drives enablement with an empty select.
    let resolved = config::resolve(
        &[],
        &[],
        &std::collections::BTreeMap::new(),
        &all_rules(),
        &presets(),
        &[],
        &loaded.manifest,
    )
    .unwrap();
    assert!(resolved.rules.contains_key("empty-catch"));
    let (_, settings) = resolved.rules.get("empty-catch").unwrap();
    assert_eq!(settings.severity, javalint_core::Severity::Warning);

    // The manifest wins over ignore (it is the project's source of
    // truth); disabling happens by commenting the entry out, setting
    // severity = "off" in rules/*.toml, or a [rules.<id>] override.
    let resolved = config::resolve(
        &["checkstyle".to_string()],
        &["empty-catch".to_string()],
        &std::collections::BTreeMap::new(),
        &all_rules(),
        &presets(),
        &[],
        &loaded.manifest,
    )
    .unwrap();
    assert!(resolved.rules.contains_key("empty-catch"));

    // override to off
    let mut overrides = std::collections::BTreeMap::new();
    overrides.insert(
        "empty-catch".to_string(),
        javalint_core::RuleEntry {
            severity: Some("off".to_string()),
            options: Default::default(),
        },
    );
    let resolved = config::resolve(
        &[],
        &[],
        &overrides,
        &all_rules(),
        &presets(),
        &[],
        &loaded.manifest,
    )
    .unwrap();
    // [rules.<id>] wins over the manifest.
    assert!(!resolved.rules.contains_key("empty-catch"));
}

#[test]
fn manifest_severity_and_options_win_over_select() {
    // line-too-long is in checkstyle at warning/max=120; the manifest
    // pins max=5 — the manifest wins over the preset default.
    let dir = temp_rules_dir(
        "options",
        "[[rule]]\nid = \"line-too-long\"\nseverity = \"error\"\nmax = 5\n",
    );
    let loaded = load_rules_dir(&dir).unwrap();
    let src = "class A {\n    String s = \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\";\n}\n";
    let v = run_with_custom(loaded.rules, &loaded.manifest, &["checkstyle"], src);
    let found: Vec<&javalint_core::Violation> =
        v.iter().filter(|x| x.rule_id == "line-too-long").collect();
    assert_eq!(found.len(), 2, "violations: {v:#?}");
    assert_eq!(found[0].severity, javalint_core::Severity::Error);
    assert!(
        found[0].message.contains("exceeds 5"),
        "message: {}",
        found[0].message
    );
}
