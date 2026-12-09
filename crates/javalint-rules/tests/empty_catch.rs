use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use javalint_core::{Engine, Rule, RuleSettings, Violation};
use javalint_rules::errorprone::empty_catch::EmptyCatch;

fn run_rules(rules: Vec<Arc<dyn Rule>>, src: &str) -> Vec<Violation> {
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

#[test]
fn pass_cases_have_no_violations() {
    for src in [
        include_str!("cases/empty-catch/pass/handled.java"),
        include_str!("cases/empty-catch/pass/rethrow.java"),
    ] {
        let violations = run_rules(vec![Arc::new(EmptyCatch)], src);
        assert!(
            violations.is_empty(),
            "unexpected violations: {violations:?}"
        );
    }
}

#[test]
fn empty_catch_is_flagged() {
    let violations = run_rules(
        vec![Arc::new(EmptyCatch)],
        include_str!("cases/empty-catch/fail/bare.java"),
    );
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].rule_id, "empty-catch");
    assert_eq!(violations[0].line, 5);
    assert_eq!(violations[0].severity, javalint_core::Severity::Error);
}

#[test]
fn comment_only_catch_is_still_flagged() {
    let violations = run_rules(
        vec![Arc::new(EmptyCatch)],
        include_str!("cases/empty-catch/fail/comment_only.java"),
    );
    assert_eq!(
        violations.len(),
        1,
        "comments do not make a catch block non-empty"
    );
}

#[test]
fn suppression_comment_silences_next_line() {
    let src = r#"public class Suppressed {
    void run() {
        try {
            process();
        }
        // javalint-disable-next-line empty-catch
        catch (RuntimeException e) {
        } catch (IllegalStateException e) {
        }
    }

    void process() {}
}
"#;
    let violations = run_rules(vec![Arc::new(EmptyCatch)], src);
    // The suppressed catch (line 7) is silenced; the unannotated one (line 8) is not.
    assert_eq!(violations.len(), 1);
    assert_eq!(violations[0].line, 8);
}

#[test]
fn file_wide_suppression_without_ids_silences_everything() {
    let src = r#"/* javalint-disable-file */
public class WholeFile {
    void run() {
        try {
            process();
        } catch (RuntimeException e) {
        }
    }

    void process() {}
}
"#;
    let violations = run_rules(vec![Arc::new(EmptyCatch)], src);
    assert!(violations.is_empty());
}
