mod common;

use std::path::PathBuf;

use javalint_core::Category;
use javalint_rules::{all_rules, load_rules_dir, presets};

fn temp_dir(tag: &str, file: &str, content: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("javalint-lua-test-{tag}"));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    std::fs::write(dir.join(file), content).expect("write lua rule");
    dir
}

fn flag_long_strings() -> &'static str {
    r#"
RULE = {
  id = "no-long-string",
  severity = "error",
  description = "禁止 40 字符以上的字符串字面量",
}
local function visit(node, fn)
  fn(node)
  for _, child in ipairs(node.children or {}) do visit(child, fn) end
end
function check(ctx)
  visit(ctx.root, function(node)
    if node.kind == "string_literal" and #node.text > 40 then
      ctx:report(node.line, "禁止 40 字符以上的字符串字面量")
    end
  end)
end
"#
}

#[test]
fn lua_rule_loads_and_fires() {
    let dir = temp_dir("basic", "no-long-string.lua", flag_long_strings());
    let loaded = load_rules_dir(&dir).unwrap();
    assert_eq!(loaded.rules.len(), 1);
    assert!(loaded.manifest.is_empty());
    let rule = &loaded.rules[0];
    assert_eq!(rule.meta().id, "no-long-string");
    assert_eq!(rule.meta().category, Category::Custom);
    assert_eq!(rule.meta().default_severity, javalint_core::Severity::Error);

    let src = "class A {\n    String s = \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\";\n}\n";
    let v = common::run_rules(loaded.rules.clone(), src);
    assert_eq!(v.len(), 1, "violations: {v:#?}");
    assert_eq!(v[0].rule_id, "no-long-string");
    assert_eq!(v[0].line, 2);
    assert_eq!(v[0].message, "禁止 40 字符以上的字符串字面量");

    // Always-on: fires under any preset selection.
    let v = common::run_with_custom(loaded.rules, &loaded.manifest, &["checkstyle"], src);
    assert!(v.iter().any(|x| x.rule_id == "no-long-string"));
}

#[test]
fn lua_rule_without_rule_table_is_skipped() {
    let dir = temp_dir("template", "template.lua", "-- fully commented template\n");
    let loaded = load_rules_dir(&dir).unwrap();
    assert!(loaded.rules.is_empty());
}

#[test]
fn lua_broken_syntax_is_a_load_error() {
    let dir = temp_dir("broken", "broken.lua", "function check( unclosed\n");
    assert!(load_rules_dir(&dir).is_err());
}

#[test]
fn lua_missing_check_is_a_load_error() {
    let dir = temp_dir(
        "nocheck",
        "nocheck.lua",
        "RULE = { id = \"only-meta\", severity = \"warning\" }\n",
    );
    assert!(load_rules_dir(&dir).is_err());
}

#[test]
fn lua_sandbox_blocks_io_and_script_errors_dont_crash() {
    // io is not available in the sandbox; the script errors on every file
    // and yields no findings — the run itself must not crash.
    let dir = temp_dir(
        "sandbox",
        "uses-io.lua",
        "RULE = { id = \"uses-io\", severity = \"warning\" }\nfunction check(ctx)\n  io.write(\"nope\")\nend\n",
    );
    let loaded = load_rules_dir(&dir).unwrap();
    assert_eq!(loaded.rules.len(), 1);
    let src = "class A {}\n";
    let v = common::run_rules(loaded.rules.clone(), src);
    assert!(v.is_empty());
}

#[test]
fn lua_rules_coexist_with_toml_manifest() {
    let dir = temp_dir("mixed", "mixed.lua", flag_long_strings());
    std::fs::write(
        dir.join("checkstyle.toml"),
        "[[rule]]\nid = \"empty-catch\"\nseverity = \"error\"\n",
    )
    .unwrap();
    let loaded = load_rules_dir(&dir).unwrap();
    assert_eq!(loaded.rules.len(), 1);
    assert_eq!(loaded.manifest.len(), 1);
    assert_eq!(loaded.manifest[0].id, "empty-catch");

    // Empty select + manifest => manifest rules plus the lua rule only.
    let resolved = javalint_core::config::resolve(
        &[],
        &[],
        &std::collections::BTreeMap::new(),
        &all_rules(),
        &presets(),
        &loaded.rules,
        &loaded.manifest,
    )
    .unwrap();
    assert_eq!(resolved.rules.len(), 2);
    assert!(resolved.rules.contains_key("empty-catch"));
    assert!(resolved.rules.contains_key("no-long-string"));
}
