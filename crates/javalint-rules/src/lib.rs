//! javalint-rules: the built-in rule set, grouped by category.
//!
//! One rule = one module, with its documentation as a doc string passed to
//! `rule_meta!` (single source of truth for docs/rules generation).

pub mod custom;
pub mod design;
pub mod errorprone;
pub mod lua_rule;
pub mod naming;
pub mod security;
pub mod style;
pub mod unused;

use std::collections::BTreeMap;
use std::sync::Arc;

use javalint_core::rule::Rule;

/// Every rule javalint ships, in stable order.
pub fn all_rules() -> Vec<Arc<dyn Rule>> {
    let mut rules: Vec<Arc<dyn Rule>> = Vec::new();
    rules.extend(design::rules());
    rules.extend(naming::rules());
    rules.extend(style::rules());
    rules.extend(errorprone::rules());
    rules.extend(unused::rules());
    rules.extend(security::rules());
    rules
}

/// Named presets a config can `select`. `recommended` is handled separately
/// (every rule) and is not listed here.
///
/// The `checkstyle` preset is the quality-impact rule set: defect detection
/// (errorprone), complexity/design limits, and dead code — no formatting or
/// naming noise. Teams tailor it in the generated `.javalint/javalint.toml`.
pub fn presets() -> javalint_core::Presets {
    let mut presets: javalint_core::Presets = BTreeMap::new();
    presets.insert(
        "checkstyle",
        vec![
            // 缺陷（errorprone）
            "empty-catch",
            "equals-without-hashcode",
            "switch-without-default",
            "system-out-print",
            "missing-override-annotation",
            "no-catch-runtime-exception",
            "throw-generic-exception",
            "no-print-stack-trace",
            "thread-pool-not-executors",
            "thread-create-directly",
            "foreach-no-add-remove",
            "equals-constant-first",
            "pojo-tostring-required",
            // 复杂度（design）
            "cyclomatic-complexity",
            "method-too-long",
            "class-too-long",
            "too-many-parameters",
            "deep-nesting",
            "string-concat-in-loop",
            "collection-initial-size",
            // 死代码（unused）
            "unused-import",
            "unused-local-variable",
            "unused-private-field",
            "unused-private-method",
            "unused-private-nested-class",
        ],
    );
    presets.insert(
        "security",
        vec![
            "hardcoded-credential",
            "weak-hash",
            "weak-encryption",
            "predictable-random",
            "sql-injection-concat",
            "insecure-deserialization",
            "xxe-unsafe-xml",
        ],
    );
    presets
}

/// Loads the team rule manifest (built-in enablement entries) and custom
/// regex rules from `.javalint/rules/*.toml`.
pub use custom::{load_rules_dir, LoadedRules};

pub mod util;
