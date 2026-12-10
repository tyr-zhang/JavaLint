use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::sync::Arc;

use crate::rule::{Category, Rule, Severity};

pub const CONFIG_DIR: &str = ".javalint";
pub const CONFIG_FILE: &str = "javalint.toml";

/// The on-disk configuration: `.javalint/javalint.toml`.
#[derive(Debug, Default, Deserialize)]
pub struct ConfigFile {
    /// Presets, categories, or rule IDs to enable. Defaults to `recommended`.
    #[serde(default)]
    pub select: Vec<String>,
    /// Rules or categories to disable entirely.
    #[serde(default)]
    pub ignore: Vec<String>,
    /// Per-rule overrides: severity and rule-specific options.
    #[serde(default)]
    pub rules: BTreeMap<String, RuleEntry>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RuleEntry {
    /// `error`, `warning`, or `off`. A non-off value enables the rule even
    /// when it is not selected by `select`.
    pub severity: Option<String>,
    /// Rule-specific options (flattened: siblings of `severity`).
    #[serde(flatten)]
    pub options: toml::Table,
}

/// Walks up from `start` looking for `.javalint/javalint.toml`.
pub fn discover_config(start: &Path) -> Option<PathBuf> {
    let mut current = Some(start);
    while let Some(dir) = current {
        let candidate = dir.join(CONFIG_DIR).join(CONFIG_FILE);
        if candidate.is_file() {
            return Some(candidate);
        }
        current = dir.parent();
    }
    None
}

pub fn load_config(path: &Path) -> Result<ConfigFile> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("cannot read config file {}", path.display()))?;
    toml::from_str(&raw).with_context(|| format!("invalid config file {}", path.display()))
}

fn severity_from_config(s: &str) -> Option<Option<Severity>> {
    match s {
        "error" => Some(Some(Severity::Error)),
        "warning" => Some(Some(Severity::Warning)),
        "off" => Some(None),
        _ => None,
    }
}

/// The result of config resolution: the enabled rules with their settings.
pub struct Resolved {
    pub rules: BTreeMap<&'static str, (Arc<dyn Rule>, crate::rule::RuleSettings)>,
}

/// Named rule bundles a config can select (e.g. `alibaba`, `security`).
/// Populated by the rules crate; core stays rule-agnostic.
pub type Presets = BTreeMap<&'static str, Vec<&'static str>>;

/// One rule entry from the project manifest (`.javalint/rules/*.toml`):
/// enables a built-in rule and pins its severity. A `None` severity uses
/// the rule's default.
#[derive(Debug, Clone)]
pub struct ManifestEntry {
    pub id: String,
    pub severity: Option<Severity>,
    pub options: toml::Table,
}

/// Resolves selection, ignore, and per-rule overrides into concrete settings.
///
/// Select entries: `recommended` (every rule), a preset name, a category
/// name, or a rule ID. `ignore` removes rules. `[rules.<id>] severity`
/// overrides; a non-off severity enables a rule that was not selected;
/// `off` disables.
pub fn resolve(
    select: &[String],
    ignore: &[String],
    overrides: &BTreeMap<String, RuleEntry>,
    all_rules: &[Arc<dyn Rule>],
    presets: &Presets,
    always_on: &[Arc<dyn Rule>],
    manifest: &[ManifestEntry],
) -> Result<Resolved> {
    let mut chosen: BTreeMap<&'static str, (Arc<dyn Rule>, Severity)> = BTreeMap::new();

    // An empty select enables nothing beyond the manifest and always-on
    // custom rules. The CLI applies the `recommended` fallback for bare
    // runs without a manifest — resolution itself stays mechanical.
    if select.is_empty() {
        // no built-in selection
    } else {
        for entry in select {
            match entry.as_str() {
                "recommended" => {
                    for rule in all_rules {
                        chosen.insert(rule.meta().id, (rule.clone(), rule.meta().default_severity));
                    }
                }
                category if Category::parse(category).is_some() => {
                    let cat = Category::parse(category).unwrap();
                    for rule in all_rules.iter().filter(|r| r.meta().category == cat) {
                        chosen.insert(rule.meta().id, (rule.clone(), rule.meta().default_severity));
                    }
                }
                preset if presets.contains_key(preset) => {
                    for rule_id in &presets[preset] {
                        let rule = all_rules
                            .iter()
                            .find(|r| r.meta().id == *rule_id)
                            .ok_or_else(|| {
                                anyhow::anyhow!(
                                    "preset `{preset}` references unknown rule `{rule_id}`"
                                )
                            })?;
                        chosen.insert(rule.meta().id, (rule.clone(), rule.meta().default_severity));
                    }
                }
                id => {
                    let rule = all_rules
                        .iter()
                        .find(|r| r.meta().id == id)
                        .ok_or_else(|| {
                            anyhow::anyhow!(
                                "unknown select entry `{id}`: not a preset, category, or rule id"
                            )
                        })?;
                    chosen.insert(rule.meta().id, (rule.clone(), rule.meta().default_severity));
                }
            }
        }
    }

    for entry in ignore {
        match Category::parse(entry) {
            Some(cat) => chosen.retain(|_, (r, _)| r.meta().category != cat),
            None => {
                // Custom (always-on) rules are ignoreable by id too.
                let known = all_rules.iter().any(|r| r.meta().id == entry)
                    || always_on.iter().any(|r| r.meta().id == entry);
                if !known {
                    bail!("unknown ignore entry `{entry}`: not a category or rule id");
                }
                chosen.remove(entry.as_str());
            }
        }
    }

    // The project manifest (.javalint/rules/*.toml) enables built-in rules
    // and pins severities; it wins over select/ignore, `off` disables.
    let mut manifest_options: BTreeMap<String, toml::Table> = BTreeMap::new();
    for entry in manifest {
        let Some(rule) = all_rules.iter().find(|r| r.meta().id == entry.id) else {
            bail!("manifest entry `{}`: unknown rule id", entry.id);
        };
        if !entry.options.is_empty() {
            manifest_options.insert(entry.id.clone(), entry.options.clone());
        }
        // Manifest ids are process-lifetime (like rule metas); leak to get
        // the 'static key the chosen map requires. Unconditional insert:
        // the manifest wins over select defaults (documented layering).
        let id: &'static str = Box::leak(entry.id.clone().into_boxed_str());
        match entry.severity {
            Some(sev) => {
                chosen.insert(id, (rule.clone(), sev));
            }
            None => {
                chosen.insert(id, (rule.clone(), rule.meta().default_severity));
            }
        }
    }

    // Custom (always-on) rules accept per-rule overrides by id as well.
    let find_rule = |id: &str| -> Option<Arc<dyn Rule>> {
        all_rules
            .iter()
            .find(|r| r.meta().id == id)
            .cloned()
            .or_else(|| always_on.iter().find(|r| r.meta().id == id).cloned())
    };
    for (id, entry) in overrides {
        let Some(rule) = find_rule(id) else {
            bail!("[rules.{id}]: unknown rule id (typo, or the rule does not exist)");
        };
        let severity = match entry.severity.as_deref() {
            None => chosen.get(id.as_str()).map(|(_, s)| *s),
            Some(raw) => match severity_from_config(raw) {
                Some(Some(sev)) => Some(sev),
                Some(None) => None, // "off"
                None => bail!(
                    "[rules.{id}] severity: expected `error`, `warning`, or `off`, got `{raw}`"
                ),
            },
        };
        match severity {
            Some(sev) => {
                chosen.insert(rule.meta().id, (rule.clone(), sev));
            }
            None => {
                chosen.remove(id.as_str());
            }
        }
    }

    // Custom rules from .javalint/rules/ are always enabled unless
    // ignored or overridden to off — the directory's config is the source
    // of truth.
    let custom_ignored = |id: &str| -> bool {
        ignore.iter().any(|entry| {
            entry == id || Category::parse(entry).is_some_and(|cat| cat == Category::Custom)
        })
    };
    for rule in always_on {
        let id = rule.meta().id;
        if chosen.contains_key(id) || custom_ignored(id) {
            continue;
        }
        let severity = overrides
            .get(id)
            .and_then(|e| e.severity.as_deref())
            .and_then(severity_from_config)
            .unwrap_or(Some(rule.meta().default_severity));
        if let Some(sev) = severity {
            chosen.insert(id, (rule.clone(), sev));
        }
    }

    let mut rules = BTreeMap::new();
    for (id, (rule, severity)) in chosen {
        // Precedence: [rules.<id>] in javalint.toml wins over manifest
        // entry options.
        let options = overrides
            .get(id)
            .map(|e| e.options.clone())
            .or_else(|| manifest_options.get(id).cloned())
            .unwrap_or_default();
        rules.insert(id, (rule, crate::rule::RuleSettings { severity, options }));
    }
    Ok(Resolved { rules })
}

/// Extracts a `HashMap<&'static str, RuleSettings>` for the engine.
pub fn settings_map(
    resolved: &Resolved,
) -> std::collections::HashMap<&'static str, crate::rule::RuleSettings> {
    resolved
        .rules
        .iter()
        .map(|(id, (_, settings))| (*id, settings.clone()))
        .collect()
}
