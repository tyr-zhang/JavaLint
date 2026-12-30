//! Project-local configuration: `.javalint/config.toml` plus the rules directory.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use crate::diagnostic::Severity;

pub const CONFIG_DIR: &str = ".javalint";
pub const CONFIG_FILE: &str = "config.toml";

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ConfigFile {
    pub compile: CompileConfig,
    pub lint: LintConfig,
}

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct CompileConfig {
    /// Run javac over all discovered sources before linting (default: false for fast agent loops).
    pub enabled: bool,
    /// Value passed to `javac --release` (e.g. "8", "17"). Default: JDK default.
    pub release: Option<String>,
    pub encoding: String,
    /// Extra classpath entries; relative paths resolve against the config root.
    pub classpath: Vec<String>,
    /// Downgrade "cannot find symbol" / "package does not exist" to warnings.
    pub ignore_missing_dependencies: bool,
}

impl Default for CompileConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            release: None,
            encoding: "UTF-8".into(),
            classpath: Vec::new(),
            ignore_missing_dependencies: false,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct LintConfig {
    /// Built-in strategy: minimal, recommended, or all.
    pub preset: String,
    /// Rules directory, relative to the config root.
    pub rules_dir: String,
    pub enable: Vec<String>,
    pub disable: Vec<String>,
    /// Whether `// javalint:ignore` is allowed to suppress `severity = "error"` rules.
    pub allow_ignore_errors: bool,
}

impl Default for LintConfig {
    fn default() -> Self {
        Self {
            preset: "recommended".into(),
            rules_dir: "rules".into(),
            enable: Vec::new(),
            disable: Vec::new(),
            allow_ignore_errors: false,
        }
    }
}

pub struct LoadedConfig {
    pub path: Option<PathBuf>,
    pub root: PathBuf,
    pub config: ConfigFile,
}

impl LoadedConfig {
    pub fn default_at(root: PathBuf) -> Self {
        Self {
            path: None,
            root,
            config: ConfigFile::default(),
        }
    }
}

/// Per-rule settings from `.javalint/rules/builtin.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct RuleSettings {
    pub severity: Severity,
    #[serde(default = "empty_options")]
    pub options: toml::Value,
}

fn empty_options() -> toml::Value {
    toml::Value::Table(toml::map::Map::new())
}

impl Default for RuleSettings {
    fn default() -> Self {
        Self {
            severity: Severity::Warning,
            options: toml::Value::Table(toml::map::Map::new()),
        }
    }
}

impl RuleSettings {
    fn get(&self, key: &str) -> Option<&toml::Value> {
        self.options.get(key)
    }

    pub fn usize_option(&self, key: &str, default: usize) -> usize {
        self.get(key)
            .and_then(toml::Value::as_integer)
            .and_then(|value| usize::try_from(value).ok())
            .unwrap_or(default)
    }
}

/// Find the nearest `.javalint/config.toml`, starting at `from` and walking
/// up. A config applies to the whole run; there is no cascading.
pub fn discover(from: &Path) -> Result<LoadedConfig> {
    let start = if from.is_file() {
        from.parent().unwrap_or(Path::new("."))
    } else {
        from
    };
    for dir in start.ancestors() {
        let path = dir.join(CONFIG_DIR).join(CONFIG_FILE);
        if path.is_file() {
            let text =
                fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
            let config: ConfigFile =
                toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
            validate(&config, &path)?;
            return Ok(LoadedConfig {
                root: dir.to_path_buf(),
                path: Some(path),
                config,
            });
        }
    }
    Ok(LoadedConfig::default_at(start.to_path_buf()))
}

fn validate(config: &ConfigFile, path: &Path) -> Result<()> {
    if !matches!(
        config.lint.preset.as_str(),
        "minimal" | "recommended" | "all"
    ) {
        bail!(
            "in {}: lint.preset must be minimal, recommended, or all (got {:?})",
            path.display(),
            config.lint.preset
        );
    }
    if config.compile.encoding.trim().is_empty() {
        bail!("in {}: compile.encoding must not be empty", path.display());
    }
    Ok(())
}

/// Scaffold a project-local configuration without clobbering existing files.
pub fn init(root: &Path) -> Result<Vec<PathBuf>> {
    let dir = root.join(CONFIG_DIR);
    let rules = dir.join("rules");
    let custom = rules.join("custom");
    fs::create_dir_all(&custom)?;

    let mut files = vec![
        (
            dir.join(CONFIG_FILE),
            include_str!("../templates/config.toml"),
        ),
        (
            rules.join("builtin.toml"),
            include_str!("../templates/builtin.toml"),
        ),
        (
            custom.join("README.md"),
            include_str!("../templates/custom-README.md"),
        ),
    ];
    if !dir.join(CONFIG_FILE).exists() {
        files.push((
            custom.join("best-practices.toml"),
            include_str!("../templates/default-rules.toml"),
        ));
    }
    let mut written = Vec::new();
    for (path, contents) in files {
        if path.exists() {
            continue;
        }
        fs::write(&path, contents).with_context(|| format!("writing {}", path.display()))?;
        written.push(path);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_use_instant_lint_and_recommended() {
        let config = ConfigFile::default();
        assert!(!config.compile.enabled);
        assert_eq!(config.lint.preset, "recommended");
        assert_eq!(config.lint.rules_dir, "rules");
        assert!(!config.lint.allow_ignore_errors);
    }

    #[test]
    fn settings_read_options() {
        let settings: RuleSettings = toml::from_str(
            "severity = 'error'\noptions = { max = 80, types = ['Integer', 'Long'] }",
        )
        .unwrap();
        assert_eq!(settings.severity, Severity::Error);
        assert_eq!(settings.usize_option("max", 120), 80);
    }
}
