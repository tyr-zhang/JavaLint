//! javalint-rules: the built-in rule set, grouped by category.
//!
//! One rule = one module, with its documentation as a doc string passed to
//! `rule_meta!` (single source of truth for docs/rules generation).

pub mod errorprone;
pub mod naming;
pub mod style;

use std::sync::Arc;

use javalint_core::rule::Rule;

/// Every rule javalint ships, in stable order.
pub fn all_rules() -> Vec<Arc<dyn Rule>> {
    let mut rules: Vec<Arc<dyn Rule>> = Vec::new();
    rules.extend(naming::rules());
    rules.extend(style::rules());
    rules.extend(errorprone::rules());
    rules
}

pub mod util;
