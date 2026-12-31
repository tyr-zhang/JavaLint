//! Project-local configuration: `javalint.toml` in the project root
//! (with legacy fallback to `.javalint/config.toml`), or any file via `--config <file>`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use regex::Regex;
use serde::{de, Deserialize, Deserializer};

use crate::diagnostic::Severity;
use crate::rules::custom::CustomEntry;

/// Primary config file placed directly in the project root.
pub const ROOT_CONFIG_FILE: &str = "javalint.toml";
/// Legacy config directory and filename (still discovered for backwards compatibility).
pub const CONFIG_DIR: &str = ".javalint";
pub const CONFIG_FILE: &str = "config.toml";

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ConfigFile {
    /// Target Java major version (e.g. 8, 11, 17, 21; also accepts "1.8" or "17").
    /// When omitted, javalint auto-detects from `pom.xml` or `build.gradle(.kts)`.
    #[serde(default, deserialize_with = "deserialize_opt_java_version")]
    pub java_version: Option<u8>,
    pub compile: CompileConfig,
    pub lint: LintConfig,
    /// Per-rule severity/enabled/options overrides (`[rules."<id>"]`).
    #[serde(default)]
    pub rules: HashMap<String, RuleOverride>,
    /// Inline custom rules (`[[rule]]`) defined directly inside `javalint.toml`.
    #[serde(rename = "rule", default)]
    pub custom_rules: Vec<CustomEntry>,
}

/// Parse a Java version string such as `"8"`, `"1.8"`, `"17"`, `"VERSION_1_8"`, `"VERSION_17"`.
pub fn parse_java_version(raw: &str) -> Result<u8> {
    let mut s = raw.trim().trim_matches(['"', '\'']).trim();
    if let Some(rest) = s.strip_prefix("JavaVersion.") {
        s = rest;
    }
    if let Some(rest) = s.strip_prefix("VERSION_") {
        s = rest;
    }
    let normalized = s.replace('_', ".");
    let major_str = if let Some(rest) = normalized.strip_prefix("1.") {
        rest.split('.').next().unwrap_or(rest)
    } else {
        normalized.split('.').next().unwrap_or(&normalized)
    };
    let version: u8 = major_str
        .parse()
        .with_context(|| format!("invalid Java version {raw:?} (expected e.g. 8, 11, 17, 21)"))?;
    if !(6..=30).contains(&version) {
        bail!("unsupported Java version {version} (expected 6..=30)");
    }
    Ok(version)
}

pub fn deserialize_opt_java_version<'de, D>(deserializer: D) -> Result<Option<u8>, D::Error>
where
    D: Deserializer<'de>,
{
    let val: Option<toml::Value> = Option::deserialize(deserializer)?;
    let Some(val) = val else {
        return Ok(None);
    };
    match val {
        toml::Value::Integer(n) => parse_java_version(&n.to_string())
            .map(Some)
            .map_err(de::Error::custom),
        toml::Value::String(s) => {
            if s.trim().is_empty() {
                Ok(None)
            } else {
                parse_java_version(&s).map(Some).map_err(de::Error::custom)
            }
        }
        other => Err(de::Error::custom(format!(
            "java_version must be an integer or string (got {other})"
        ))),
    }
}

/// Auto-detect target Java version from `pom.xml`, `build.gradle`, or `build.gradle.kts`,
/// walking up from `start`.
pub fn detect_java_version(start: &Path) -> Option<u8> {
    let dir = if start.is_file() {
        start.parent().unwrap_or(Path::new("."))
    } else {
        start
    };
    for ancestor in dir.ancestors() {
        let pom = ancestor.join("pom.xml");
        if pom.is_file() {
            if let Ok(text) = fs::read_to_string(&pom) {
                if let Some(v) = detect_from_pom(&text) {
                    return Some(v);
                }
            }
        }
        for gradle_name in ["build.gradle", "build.gradle.kts"] {
            let gradle = ancestor.join(gradle_name);
            if gradle.is_file() {
                if let Ok(text) = fs::read_to_string(&gradle) {
                    if let Some(v) = detect_from_gradle(&text) {
                        return Some(v);
                    }
                }
            }
        }
    }
    None
}

fn detect_from_pom(text: &str) -> Option<u8> {
    let patterns = [
        r"<maven\.compiler\.release>\s*([^<\s]+)\s*</maven\.compiler\.release>",
        r"<release>\s*([^<\s]+)\s*</release>",
        r"<java\.version>\s*([^<\s]+)\s*</java\.version>",
        r"<maven\.compiler\.source>\s*([^<\s]+)\s*</maven\.compiler\.source>",
        r"<source>\s*([^<\s]+)\s*</source>",
    ];
    for pat in patterns {
        let re = Regex::new(pat).ok()?;
        for cap in re.captures_iter(text) {
            let raw = cap.get(1)?.as_str().trim();
            if raw.starts_with("${") {
                continue;
            }
            if let Ok(v) = parse_java_version(raw) {
                return Some(v);
            }
        }
    }
    None
}

fn detect_from_gradle(text: &str) -> Option<u8> {
    let patterns = [
        r"JavaLanguageVersion\.of\(\s*([0-9]+)\s*\)",
        r#"sourceCompatibility\s*=\s*['"]?(?:JavaVersion\.)?(?:VERSION_)?([0-9_.]+)['"]?"#,
        r#"jvmTarget\s*=\s*['"]?([0-9.]+)['"]?"#,
    ];
    for pat in patterns {
        let re = Regex::new(pat).ok()?;
        if let Some(cap) = re.captures(text) {
            if let Ok(v) = parse_java_version(cap.get(1)?.as_str()) {
                return Some(v);
            }
        }
    }
    None
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleOverride {
    pub enabled: Option<bool>,
    pub severity: Option<String>,
    #[serde(default = "empty_options")]
    pub options: toml::Value,
}

impl RuleOverride {
    /// `"off"` disables a rule; any other severity must be `error` or `warning`.
    pub fn validate(&self) -> Result<()> {
        if let Some(raw) = self.severity.as_deref() {
            if raw != "off" {
                Severity::parse(raw).with_context(|| format!("invalid severity {raw:?}"))?;
            }
        }
        Ok(())
    }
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
#[serde(default, deny_unknown_fields)]
pub struct LintConfig {
    /// Rule files loaded in listed order, resolved relative to the directory
    /// containing the config file. Each may contain `[rules."<id>"]` overrides
    /// and/or `[[rule]]` custom rules.
    pub rule_files: Vec<String>,
    /// Skip Java test files (`src/test/**`, `*Test.java`, `*Tests.java`, `*IT.java`, `*TestCase.java`).
    pub ignore_tests: bool,
    /// Global exclude globs applied to all discovered `.java` files.
    pub exclude: Vec<String>,
    /// Whether `// javalint:ignore` is allowed to suppress `severity = "error"` rules.
    pub allow_ignore_errors: bool,
}

impl Default for LintConfig {
    fn default() -> Self {
        Self {
            rule_files: vec!["rules/builtin.toml".into(), "rules/custom.toml".into()],
            ignore_tests: false,
            exclude: Vec::new(),
            allow_ignore_errors: false,
        }
    }
}

pub struct LoadedConfig {
    pub path: Option<PathBuf>,
    pub root: PathBuf,
    /// Directory containing the config file (used to resolve `rule_files` and script paths).
    pub config_dir: PathBuf,
    pub config: ConfigFile,
}

impl LoadedConfig {
    pub fn default_at(root: PathBuf) -> Self {
        Self {
            path: None,
            config_dir: root.clone(),
            root,
            config: ConfigFile::default(),
        }
    }

    /// Resolve effective target Java version:
    /// CLI `--java-version` > `javalint.toml` `java_version` > `compile.release` > auto-detect (`pom.xml` / `build.gradle`).
    pub fn effective_java_version(&self, cli_override: Option<u8>) -> Option<u8> {
        cli_override
            .or(self.config.java_version)
            .or_else(|| {
                self.config
                    .compile
                    .release
                    .as_deref()
                    .and_then(|s| parse_java_version(s).ok())
            })
            .or_else(|| detect_java_version(&self.root))
    }

    /// Declared rule files in listed order, joined onto the directory containing
    /// the config file. Missing files are skipped by the loader.
    pub fn resolved_rule_files(&self) -> Vec<PathBuf> {
        self.config
            .lint
            .rule_files
            .iter()
            .map(|raw| self.config_dir.join(raw.trim()))
            .collect()
    }
}

/// Resolved per-rule settings passed to rule implementations.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct RuleSettings {
    pub severity: Severity,
    #[serde(default = "empty_options")]
    pub options: toml::Value,
}

pub fn empty_options() -> toml::Value {
    toml::Value::Table(toml::map::Map::new())
}

impl Default for RuleSettings {
    fn default() -> Self {
        Self {
            severity: Severity::Warning,
            options: empty_options(),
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

/// Load an explicit config file passed via `--config <file>`.
pub fn load_file(path: &Path) -> Result<LoadedConfig> {
    if !path.is_file() {
        bail!("config file not found: {}", path.display());
    }
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let config: ConfigFile =
        toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    validate(&config, path)?;
    let config_dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    let root = if config_dir.file_name().is_some_and(|n| n == CONFIG_DIR) {
        config_dir.parent().unwrap_or(Path::new(".")).to_path_buf()
    } else {
        config_dir.clone()
    };
    Ok(LoadedConfig {
        path: Some(path.to_path_buf()),
        root,
        config_dir,
        config,
    })
}

/// Find the nearest `.javalint/config.toml` (or root `javalint.toml`), walking up from `from`.
pub fn discover(from: &Path) -> Result<LoadedConfig> {
    let start = if from.is_file() {
        from.parent().unwrap_or(Path::new("."))
    } else {
        from
    };
    for dir in start.ancestors() {
        let dir_cfg = dir.join(CONFIG_DIR).join(CONFIG_FILE);
        if dir_cfg.is_file() {
            return load_file(&dir_cfg);
        }
        let root_cfg = dir.join(ROOT_CONFIG_FILE);
        if root_cfg.is_file() {
            return load_file(&root_cfg);
        }
    }
    Ok(LoadedConfig::default_at(start.to_path_buf()))
}

fn validate(config: &ConfigFile, path: &Path) -> Result<()> {
    if config.compile.encoding.trim().is_empty() {
        bail!("in {}: compile.encoding must not be empty", path.display());
    }
    Ok(())
}

/// Scaffold a minimal `.javalint/` configuration (`.javalint/config.toml` + `.javalint/rules/custom.toml`).
/// When `force` is false, existing files are never overwritten.
pub fn init(root: &Path, force: bool) -> Result<Vec<PathBuf>> {
    let dir = root.join(CONFIG_DIR);
    let rules = dir.join("rules");
    fs::create_dir_all(&rules)?;

    let files = [
        (
            dir.join(CONFIG_FILE),
            include_str!("../templates/config.toml"),
        ),
        (
            rules.join("builtin.toml"),
            include_str!("../templates/builtin.toml"),
        ),
        (
            rules.join("custom.toml"),
            include_str!("../templates/custom-rules.toml"),
        ),
    ];
    let mut written = Vec::new();
    for (path, contents) in files {
        if !force && path.exists() {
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
    fn defaults_enable_all_builtins_and_declare_rule_files() {
        let config = ConfigFile::default();
        assert!(!config.compile.enabled);
        assert_eq!(
            config.lint.rule_files,
            vec!["rules/builtin.toml", "rules/custom.toml"]
        );
        assert!(!config.lint.allow_ignore_errors);
    }

    #[test]
    fn resolved_rule_files_are_relative_to_config_dir() {
        let loaded = LoadedConfig {
            path: Some(PathBuf::from("/proj/.javalint/config.toml")),
            config_dir: PathBuf::from("/proj/.javalint"),
            root: PathBuf::from("/proj"),
            config: ConfigFile::default(),
        };
        assert_eq!(
            loaded.resolved_rule_files(),
            vec![
                PathBuf::from("/proj/.javalint/rules/builtin.toml"),
                PathBuf::from("/proj/.javalint/rules/custom.toml"),
            ]
        );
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

    #[test]
    fn parses_java_version_formats() {
        assert_eq!(parse_java_version("8").unwrap(), 8);
        assert_eq!(parse_java_version("1.8").unwrap(), 8);
        assert_eq!(parse_java_version("VERSION_1_8").unwrap(), 8);
        assert_eq!(parse_java_version("JavaVersion.VERSION_17").unwrap(), 17);
        assert_eq!(parse_java_version("21").unwrap(), 21);
        assert!(parse_java_version("99").is_err());
    }

    #[test]
    fn detects_java_version_from_pom_and_gradle() {
        let pom = "<project><properties><java.version>1.8</java.version><maven.compiler.source>${java.version}</maven.compiler.source></properties></project>";
        assert_eq!(detect_from_pom(pom), Some(8));

        let pom_release =
            "<project><properties><maven.compiler.release>17</maven.compiler.release></properties></project>";
        assert_eq!(detect_from_pom(pom_release), Some(17));

        let gradle = "java { toolchain { languageVersion = JavaLanguageVersion.of(21) } }";
        assert_eq!(detect_from_gradle(gradle), Some(21));

        let gradle_legacy = "sourceCompatibility = JavaVersion.VERSION_1_8";
        assert_eq!(detect_from_gradle(gradle_legacy), Some(8));
    }
}
