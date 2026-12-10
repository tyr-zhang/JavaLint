use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use javalint_core::{Engine, Rule, RuleSettings, Violation};

/// Shared harness: run a rule set over one in-memory Java source.
#[allow(dead_code)]
pub fn run_rules(rules: Vec<Arc<dyn Rule>>, src: &str) -> Vec<Violation> {
    let source = javalint_java::SourceFile::new(PathBuf::from("Test.java"), src.to_string());
    let parsed = javalint_java::parse(&source);
    let mut settings = HashMap::new();
    for rule in &rules {
        settings.insert(
            rule.meta().id,
            RuleSettings {
                severity: rule.meta().default_severity,
                options: toml::map::Map::new(),
            },
        );
    }
    Engine::new(rules).run(&source, &parsed, &settings)
}

/// Asserts a source is clean for the given rules.
#[allow(dead_code)]
pub fn expect_clean(rules: Vec<Arc<dyn Rule>>, src: &str) {
    let violations = run_rules(rules, src);
    assert!(
        violations.is_empty(),
        "unexpected violations: {violations:#?}"
    );
}

/// Ruleset minus one rule — for fixtures that predate a stricter rule.
#[allow(dead_code)]
pub fn without(all: Vec<Arc<dyn Rule>>, id: &str) -> Vec<Arc<dyn Rule>> {
    all.into_iter().filter(|r| r.meta().id != id).collect()
}
