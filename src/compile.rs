//! Compile phase: hand every discovered source to `javac` in one batch and
//! map its diagnostics into javalint's unified diagnostic stream.
//!
//! Class files go to a temporary directory — the user's tree is never
//! touched. A missing classpath is a user configuration problem, not a
//! reason to silently skip compilation: set
//! `compile.ignore_missing_dependencies = true` to downgrade resolution
//! failures (but never syntax errors) to warnings.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use regex::Regex;

use crate::config::CompileConfig;
use crate::diagnostic::{Diagnostic, Phase, Severity};

pub struct CompileReport {
    pub diagnostics: Vec<Diagnostic>,
}

pub fn run(
    files: &[PathBuf],
    config: &CompileConfig,
    java_version: Option<u8>,
    cwd: &Path,
) -> Result<CompileReport> {
    if !config.enabled || files.is_empty() {
        return Ok(CompileReport {
            diagnostics: Vec::new(),
        });
    }
    let version_out = Command::new("javac")
        .arg("-version")
        .output()
        .context("javac not found on PATH: install a JDK or set compile.enabled = false")?;
    let javac_ver_text = format!(
        "{}{}",
        String::from_utf8_lossy(&version_out.stdout),
        String::from_utf8_lossy(&version_out.stderr)
    );
    let javac_is_jdk8 = javac_ver_text.contains("1.8.");

    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let temp =
        std::env::temp_dir().join(format!("javalint-compile-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&temp).with_context(|| format!("creating {}", temp.display()))?;

    let args_file = temp.join("sources.argfile");
    let sources: String = files
        .iter()
        .map(|path| {
            let escaped = path
                .to_string_lossy()
                .replace('\\', "\\\\")
                .replace('"', "\\\"");
            format!("\"{escaped}\"\n")
        })
        .collect();
    fs::write(&args_file, sources)?;

    let mut command = Command::new("javac");
    // Diagnostics are parsed as text; pin the locale so messages are English
    // regardless of the developer's environment.
    command
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .env("LC_MESSAGES", "C")
        .arg("-J-Duser.language=en")
        .arg("-J-Duser.country=US")
        .arg("-proc:none")
        .arg("-implicit:none")
        .arg("-encoding")
        .arg(&config.encoding)
        .arg("-d")
        .arg(&temp)
        .arg(format!("@{}", args_file.display()));
    let effective_release = config
        .release
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .or_else(|| java_version.map(|v| v.to_string()));
    if let Some(release) = effective_release {
        if javac_is_jdk8 {
            command
                .arg("-source")
                .arg(&release)
                .arg("-target")
                .arg(&release);
        } else {
            command.arg(format!("--release={release}"));
        }
    }
    if !config.classpath.is_empty() {
        let entries: Vec<PathBuf> = config
            .classpath
            .iter()
            .map(|entry| {
                let path = PathBuf::from(entry);
                if path.is_absolute() {
                    path
                } else {
                    cwd.join(path)
                }
            })
            .collect();
        let joined = std::env::join_paths(entries)
            .map_err(|error| anyhow::anyhow!("invalid compile.classpath: {error}"))?;
        command.arg("-classpath").arg(joined);
    }

    let output = command
        .output()
        .with_context(|| format!("running javac (temp dir {})", temp.display()))?;
    let _ = fs::remove_dir_all(&temp);

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");
    let mut diagnostics = parse_output(&combined, config);

    if diagnostics.is_empty() && !output.status.success() {
        let detail = combined.trim();
        diagnostics.push(Diagnostic::new(
            Phase::Compile,
            None,
            1,
            1,
            Severity::Error,
            "javac-error",
            if detail.is_empty() {
                "javac failed without diagnostics"
            } else {
                detail
            },
        ));
    }
    Ok(CompileReport { diagnostics })
}

/// Parse javac's human-readable diagnostics, including the source excerpt
/// and caret lines that follow a diagnostic.
pub fn parse_output(output: &str, config: &CompileConfig) -> Vec<Diagnostic> {
    let pattern = Regex::new(
        r"^(?P<path>.+?):(?P<line>\d+)(?::(?P<col>\d+))?: (?P<kind>error|warning): (?P<msg>.*)$",
    )
    .expect("valid diagnostic regex");
    let summary = Regex::new(r"^\d+ errors?$").expect("valid summary regex");
    let mut out: Vec<Diagnostic> = Vec::new();

    for raw in output.lines() {
        let line = raw.trim_end();
        if let Some(captures) = pattern.captures(line) {
            let message = &captures["msg"];
            let is_syntax = is_syntax_error(message);
            let kind = match &captures["kind"] {
                "warning" => Severity::Warning,
                _ if config.ignore_missing_dependencies && is_missing_dependency(message) => {
                    Severity::Warning
                }
                _ => Severity::Error,
            };
            let rule = if is_syntax {
                "syntax-error"
            } else if kind == Severity::Warning {
                if is_missing_dependency(message) {
                    "javac-dependency"
                } else {
                    "javac-warning"
                }
            } else {
                "javac-error"
            };
            out.push(Diagnostic::new(
                Phase::Compile,
                Some(PathBuf::from(&captures["path"])),
                captures["line"].parse().unwrap_or(1),
                captures
                    .name("col")
                    .and_then(|value| value.as_str().parse().ok())
                    .unwrap_or(1),
                kind,
                rule,
                message,
            ));
        } else if let Some(message) = line.strip_prefix("Note: ") {
            out.push(Diagnostic::new(
                Phase::Compile,
                None,
                1,
                1,
                Severity::Warning,
                "javac-warning",
                message.trim(),
            ));
        } else if let Some(message) = line.strip_prefix("error: ") {
            out.push(Diagnostic::new(
                Phase::Compile,
                None,
                1,
                1,
                Severity::Error,
                "javac-error",
                message.trim(),
            ));
        } else if !line.trim().is_empty() && !summary.is_match(line.trim()) {
            if let Some(last) = out.last_mut() {
                let hint = last.hint.get_or_insert_with(String::new);
                if hint.lines().count() < 8 {
                    hint.push_str(line.trim_end());
                    hint.push('\n');
                }
            }
        }
    }
    for diagnostic in &mut out {
        if let Some(hint) = &mut diagnostic.hint {
            *hint = hint.trim_end().to_string();
        }
    }
    out
}

fn is_syntax_error(message: &str) -> bool {
    [
        "expected",
        "illegal start",
        "illegal character",
        "reached end of file",
        "not a statement",
        "unclosed",
        "invalid method declaration",
    ]
    .iter()
    .any(|marker| message.contains(marker))
}

fn is_missing_dependency(message: &str) -> bool {
    message.starts_with("cannot find symbol")
        || message.starts_with("cannot access")
        || (message.starts_with("package ") && message.contains("does not exist"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_syntax_error_and_caret() {
        let output =
            "src/A.java:3:5: error: ';' expected\n    int x = 1\n             ^\n1 error\n";
        let diagnostics = parse_output(output, &CompileConfig::default());
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].rule, "syntax-error");
        assert_eq!(diagnostics[0].line, 3);
        assert_eq!(diagnostics[0].column, 5);
        assert!(diagnostics[0].hint.as_ref().unwrap().contains('^'));
    }

    #[test]
    fn dependency_downgrade_never_touches_syntax() {
        let output = concat!(
            "A.java:1: error: package foo does not exist\n",
            "B.java:2: error: ';' expected\n",
        );
        let config = CompileConfig {
            ignore_missing_dependencies: true,
            ..CompileConfig::default()
        };
        let diagnostics = parse_output(output, &config);
        assert_eq!(diagnostics[0].severity, Severity::Warning);
        assert_eq!(diagnostics[0].rule, "javac-dependency");
        assert_eq!(diagnostics[1].severity, Severity::Error);
        assert_eq!(diagnostics[1].rule, "syntax-error");
    }
}
