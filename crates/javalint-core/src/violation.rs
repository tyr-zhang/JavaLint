use serde::Serialize;

use crate::rule::{Category, Severity};

/// A single finding: one rule failing at one source location with a message.
/// Positions are 1-based; columns count UTF-8 bytes.
#[derive(Debug, Clone, Serialize)]
pub struct Violation {
    pub rule_id: &'static str,
    /// `None` for engine-level diagnostics such as `syntax-error`.
    pub category: Option<Category>,
    pub severity: Severity,
    pub message: String,
    pub line: usize,
    pub col: usize,
    pub end_line: usize,
    pub end_col: usize,
}
