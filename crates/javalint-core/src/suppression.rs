use javalint_java::comment_nodes;
use tree_sitter::Tree;

use crate::violation::Violation;

/// In-source silencing: file-level (`javalint-disable-file`) and
/// line-level (`javalint-disable-next-line`) comments.
pub struct Suppressions {
    /// `Some` once a file-wide comment exists. An empty ID list silences
    /// all violations; a non-empty list silences exactly those rules.
    file_wide: Option<Vec<String>>,
    /// (applies-to line, rule IDs) from `disable-next-line`; empty IDs = all.
    next_line: Vec<(usize, Vec<String>)>,
}

fn parse_ids(rest: &str) -> Vec<String> {
    rest.split([',', ' ', '\t'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn extract(tree: &Tree, text: &str) -> Suppressions {
    let mut file_wide = None;
    let mut next_line = Vec::new();

    for node in comment_nodes(tree) {
        let raw = &text[node.byte_range()];
        // Normalize the comment body: strip `//`, `/*`, and trailing `*/`.
        let body = raw.trim_start_matches(['/', '*', ' ']);
        let body = body.trim_end_matches(['*', ' ', '/']).trim();

        if let Some(rest) = body.strip_prefix("javalint-disable-file") {
            file_wide = Some(parse_ids(rest));
        } else if let Some(rest) = body.strip_prefix("javalint-disable-next-line") {
            let comment_line = node.start_position().row + 1; // 1-based
            next_line.push((comment_line + 1, parse_ids(rest)));
        }
    }

    Suppressions {
        file_wide,
        next_line,
    }
}

impl Suppressions {
    /// True when this violation is silenced.
    pub fn suppresses(&self, violation: &Violation) -> bool {
        if let Some(ids) = &self.file_wide {
            if ids.is_empty() || ids.iter().any(|id| id == violation.rule_id) {
                return true;
            }
        }
        self.next_line.iter().any(|(line, ids)| {
            *line == violation.line
                && (ids.is_empty() || ids.iter().any(|id| id == violation.rule_id))
        })
    }
}
