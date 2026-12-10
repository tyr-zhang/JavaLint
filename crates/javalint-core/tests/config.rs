use std::collections::BTreeMap;
use std::sync::Arc;

use javalint_core::{rule_meta, Pass, RawFinding, Rule, RuleContext, Severity};

struct StyleRule;
impl Rule for StyleRule {
    rule_meta!("style-dummy", Style, Warning, "dummy style rule", "docs");
    fn pass(&self) -> Pass {
        Pass::File
    }
    fn check(&self, _ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        vec![]
    }
}

struct ErrorRule;
impl Rule for ErrorRule {
    rule_meta!(
        "error-dummy",
        Errorprone,
        Error,
        "dummy errorprone rule",
        "docs"
    );
    fn pass(&self) -> Pass {
        Pass::File
    }
    fn check(&self, _ctx: &RuleContext<'_, '_>) -> Vec<RawFinding> {
        vec![]
    }
}

fn registry() -> Vec<Arc<dyn Rule>> {
    vec![Arc::new(StyleRule), Arc::new(ErrorRule)]
}

fn ids(resolved: &javalint_core::Resolved) -> Vec<&'static str> {
    resolved.rules.keys().copied().collect()
}

fn severities(resolved: &javalint_core::Resolved) -> Vec<Severity> {
    resolved.rules.values().map(|(_, s)| s.severity).collect()
}

#[test]
fn recommended_enables_everything_at_default_severity() {
    let r = javalint_core::config::resolve(
        &["recommended".to_string()],
        &[],
        &BTreeMap::new(),
        &registry(),
        &BTreeMap::new(),
        &[] as &[std::sync::Arc<dyn Rule>],
        &[],
    )
    .unwrap();
    assert_eq!(ids(&r), vec!["error-dummy", "style-dummy"]);
    assert_eq!(severities(&r), vec![Severity::Error, Severity::Warning]);
}

#[test]
fn empty_select_without_manifest_enables_nothing() {
    // The CLI provides the `recommended` fallback for bare runs; resolve
    // itself treats an empty select as "nothing beyond manifest/custom".
    let r = javalint_core::config::resolve(
        &[],
        &[],
        &BTreeMap::new(),
        &registry(),
        &BTreeMap::new(),
        &[],
        &[],
    )
    .unwrap();
    assert_eq!(ids(&r).len(), 0);
}

#[test]
fn category_select_enables_only_that_category() {
    let r = javalint_core::config::resolve(
        &["style".to_string()],
        &[],
        &BTreeMap::new(),
        &registry(),
        &BTreeMap::new(),
        &[] as &[std::sync::Arc<dyn Rule>],
        &[],
    )
    .unwrap();
    assert_eq!(ids(&r), vec!["style-dummy"]);
}

#[test]
fn unknown_select_entry_is_a_config_error() {
    let err = javalint_core::config::resolve(
        &["no-such-rule".to_string()],
        &[],
        &BTreeMap::new(),
        &registry(),
        &BTreeMap::new(),
        &[] as &[std::sync::Arc<dyn Rule>],
        &[],
    )
    .err()
    .expect("expected a config error");
    assert!(err.to_string().contains("no-such-rule"));
}

#[test]
fn ignore_removes_rules_and_categories() {
    let r = javalint_core::config::resolve(
        &["recommended".to_string()],
        &["style".to_string()],
        &BTreeMap::new(),
        &registry(),
        &BTreeMap::new(),
        &[] as &[std::sync::Arc<dyn Rule>],
        &[],
    )
    .unwrap();
    assert_eq!(ids(&r), vec!["error-dummy"]);
}

#[test]
fn override_can_disable_enable_and_escalate() {
    // off removes a selected rule
    let mut rules = BTreeMap::new();
    rules.insert(
        "error-dummy".to_string(),
        javalint_core::RuleEntry {
            severity: Some("off".to_string()),
            options: Default::default(),
        },
    );
    let r = javalint_core::config::resolve(
        &["recommended".to_string()],
        &[],
        &rules,
        &registry(),
        &BTreeMap::new(),
        &[] as &[std::sync::Arc<dyn Rule>],
        &[],
    )
    .unwrap();
    assert_eq!(ids(&r), vec!["style-dummy"]);

    // non-off severity enables an unselected rule
    let mut rules = BTreeMap::new();
    rules.insert(
        "error-dummy".to_string(),
        javalint_core::RuleEntry {
            severity: Some("warning".to_string()),
            options: Default::default(),
        },
    );
    let r = javalint_core::config::resolve(
        &["style".to_string()],
        &[],
        &rules,
        &registry(),
        &BTreeMap::new(),
        &[] as &[std::sync::Arc<dyn Rule>],
        &[],
    )
    .unwrap();
    assert_eq!(ids(&r), vec!["error-dummy", "style-dummy"]);
    assert_eq!(severities(&r), vec![Severity::Warning, Severity::Warning]);
}
