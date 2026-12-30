//! Diagnostic model and output renderers shared by both phases.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn parse(value: &str) -> anyhow::Result<Self> {
        match value {
            "error" => Ok(Self::Error),
            "warning" => Ok(Self::Warning),
            other => anyhow::bail!("unknown severity {other:?} (expected error or warning)"),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Compile,
    Lint,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Diagnostic {
    pub phase: Phase,
    #[serde(serialize_with = "serialize_path")]
    pub file: Option<PathBuf>,
    pub line: usize,
    pub column: usize,
    pub severity: Severity,
    pub rule: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

fn serialize_path<S>(path: &Option<PathBuf>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    match path {
        Some(path) => serializer.serialize_some(&path.to_string_lossy().into_owned()),
        None => serializer.serialize_none(),
    }
}

impl Diagnostic {
    pub fn new(
        phase: Phase,
        file: Option<PathBuf>,
        line: usize,
        column: usize,
        severity: Severity,
        rule: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            phase,
            file,
            line,
            column,
            severity,
            rule: rule.into(),
            message: message.into(),
            fix: None,
            hint: None,
        }
    }

    pub fn with_fix(mut self, fix: Option<String>) -> Self {
        self.fix = fix.filter(|text| !text.trim().is_empty());
        self
    }

    /// Stable order for text, compact, and JSON output.
    pub fn sort_key(&self) -> (u8, String, usize, usize, String) {
        (
            match self.phase {
                Phase::Compile => 0,
                Phase::Lint => 1,
            },
            self.file
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
            self.line,
            self.column,
            self.rule.clone(),
        )
    }
}

#[derive(Debug, Serialize)]
struct JsonReport<'a> {
    summary: Summary,
    diagnostics: &'a [Diagnostic],
}

#[derive(Debug, Serialize)]
struct Summary {
    files: usize,
    rules: usize,
    errors: usize,
    warnings: usize,
    strict: bool,
    exit_code: u8,
}

pub fn errors(diagnostics: &[Diagnostic]) -> usize {
    diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count()
}

pub fn warnings(diagnostics: &[Diagnostic]) -> usize {
    diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Warning)
        .count()
}

pub fn exit_code(diagnostics: &[Diagnostic], strict: bool) -> u8 {
    if errors(diagnostics) > 0 || (strict && warnings(diagnostics) > 0) {
        1
    } else {
        0
    }
}

pub fn render_text(
    diagnostics: &[Diagnostic],
    cwd: &Path,
    files: usize,
    rules: usize,
    strict: bool,
) -> String {
    let mut out = String::new();
    let mut phase = None;
    for diagnostic in diagnostics {
        if Some(diagnostic.phase) != phase {
            if phase.is_some() {
                out.push('\n');
            }
            out.push_str(match diagnostic.phase {
                Phase::Compile => "== compile ==\n",
                Phase::Lint => "== lint ==\n",
            });
            phase = Some(diagnostic.phase);
        }
        let location = match &diagnostic.file {
            Some(file) => format!(
                "{}:{}:{}",
                display_path(file, cwd),
                diagnostic.line,
                diagnostic.column
            ),
            None => "<project>".to_string(),
        };
        out.push_str(&format!(
            "{location} {} [{}] {}\n",
            diagnostic.severity.as_str(),
            diagnostic.rule,
            diagnostic.message
        ));
        if let Some(fix) = &diagnostic.fix {
            out.push_str(&format!("    fix: {fix}\n"));
        }
        if let Some(hint) = &diagnostic.hint {
            for line in hint.lines() {
                out.push_str(&format!("    {line}\n"));
            }
        }
    }
    let errs = errors(diagnostics);
    let warns = warnings(diagnostics);
    let summary = if diagnostics.is_empty() {
        format!("✔ no problems · checked {files} files with {rules} rules")
    } else {
        format!(
            "✖ {} problems ({errs} errors, {warns} warnings) · checked {files} files with {rules} rules{}",
            errs + warns,
            if strict { " (strict)" } else { "" },
        )
    };
    out.push('\n');
    out.push_str(&summary);
    out.push('\n');
    out
}

/// Token-efficient one-line-per-finding format designed for AI coding agents.
pub fn render_compact(diagnostics: &[Diagnostic], cwd: &Path) -> String {
    let mut out = String::new();
    for diagnostic in diagnostics {
        let location = match &diagnostic.file {
            Some(file) => format!(
                "{}:{}:{}",
                display_path(file, cwd),
                diagnostic.line,
                diagnostic.column
            ),
            None => "<project>".to_string(),
        };
        out.push_str(&format!(
            "{location} {} [{}] {}",
            diagnostic.severity.as_str(),
            diagnostic.rule,
            diagnostic.message
        ));
        if let Some(fix) = &diagnostic.fix {
            out.push_str(&format!(" | fix: {fix}"));
        }
        out.push('\n');
    }
    out
}

pub fn render_json(
    diagnostics: &[Diagnostic],
    files: usize,
    rules: usize,
    strict: bool,
) -> anyhow::Result<String> {
    let report = JsonReport {
        summary: Summary {
            files,
            rules,
            errors: errors(diagnostics),
            warnings: warnings(diagnostics),
            strict,
            exit_code: exit_code(diagnostics, strict),
        },
        diagnostics,
    };
    Ok(format!("{}\n", serde_json::to_string_pretty(&report)?))
}

/// Paths in output are project-relative when possible.
pub fn display_path(path: &Path, cwd: &Path) -> String {
    path.strip_prefix(cwd)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes_respect_strict() {
        let diagnostics = [Diagnostic::new(
            Phase::Lint,
            None,
            1,
            1,
            Severity::Warning,
            "warn",
            "",
        )];
        assert_eq!(exit_code(&diagnostics, false), 0);
        assert_eq!(exit_code(&diagnostics, true), 1);
    }

    #[test]
    fn compact_format_is_single_line_with_fix() {
        let diag = Diagnostic::new(
            Phase::Lint,
            Some(PathBuf::from("src/A.java")),
            10,
            5,
            Severity::Error,
            "no-str-eq",
            "Use equals().",
        )
        .with_fix(Some("Objects.equals(a, b)".into()));
        let rendered = render_compact(&[diag], Path::new("."));
        assert_eq!(
            rendered,
            "src/A.java:10:5 error [no-str-eq] Use equals(). | fix: Objects.equals(a, b)\n"
        );
    }
}
