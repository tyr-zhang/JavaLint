//! javalint-rules: the built-in rule set, grouped by category.
//!
//! One rule = one module, with its documentation as a doc string passed to
//! `rule_meta!` (single source of truth for docs/rules generation).

pub mod design;
pub mod errorprone;
pub mod naming;
pub mod security;
pub mod style;
pub mod unused;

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
/// The `alibaba` preset implements the syntax-checkable items of the Alibaba
/// Java Coding Guidelines (https://alibaba.github.io/Alibaba-Java-Coding-Guidelines/).
/// Manual 【强制】 items map to `error` severity, 【推荐】 to `warning`, via each
/// rule's default severity.
pub fn presets() -> javalint_core::Presets {
    let mut presets: javalint_core::Presets = BTreeMap::new();
    presets.insert(
        "alibaba",
        vec![
            // 命名规约
            "class-name-pascal-case",
            "method-name-camel-case",
            "constant-name-upper-snake-case",
            "variable-name-camel-case",
            "package-name-lowercase",
            "boolean-pojo-no-is-prefix",
            "abstract-class-prefix",
            "exception-class-suffix",
            // 格式规约
            "line-too-long",
            "indentation-tabs",
            "trailing-whitespace",
            "missing-newline-at-eof",
            "braces-required",
            "comment-space",
            "long-suffix-uppercase",
            // 控制语句
            "deep-nesting",
            // 异常日志
            "empty-catch",
            "no-catch-runtime-exception",
            "throw-generic-exception",
            "no-print-stack-trace",
            // OOP
            "equals-without-hashcode",
            "missing-override-annotation",
            "equals-constant-first",
            "pojo-tostring-required",
            "class-javadoc-required",
            // 并发
            "thread-pool-not-executors",
            "thread-create-directly",
            // 集合/循环
            "foreach-no-add-remove",
            "string-concat-in-loop",
            "collection-initial-size",
            // 其他
            "switch-without-default",
            "unused-import",
            "unused-local-variable",
            "unused-private-field",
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

use std::collections::BTreeMap;

pub mod util;
