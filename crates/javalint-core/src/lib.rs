//! javalint-core: domain types, rule trait, configuration, suppression model,
//! and the node-driven checking engine.

pub mod config;
pub mod engine;
pub mod rule;
pub mod suppression;
pub mod violation;

pub use config::{
    discover_config, load_config, ConfigFile, ManifestEntry, Presets, Resolved, RuleEntry,
};
pub use engine::Engine;
pub use rule::{
    Category, Pass, RawFinding, Rule, RuleContext, RuleMeta, RuleOptions, RuleSettings, Severity,
};
pub use suppression::Suppressions;
pub use violation::Violation;
