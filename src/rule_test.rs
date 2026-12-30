//! Rule self-test runner (`javalint test [paths...]`).
//!
//! Test fixtures are ordinary `.java` files annotated with comments:
//! - `// rule: <rule-id>` (optional, near top of file) scopes assertions to that
//!   rule id only, ignoring findings from unrelated rules.
//! - `// expect: <rule-id>[, <rule-id2>]` asserts that the line triggers those
//!   rule ids.
//! - Lines without `// expect:` must NOT trigger the scoped rule(s).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use crate::diagnostic::Diagnostic;
use crate::discover;
use crate::rules::{self, ActiveRule};
use crate::source::{new_parser, parse_with, SourceFile};
use crate::suppress::{find_line_comment, Suppressions};
use crate::symbols::Symbols;

pub struct TestSummary {
    pub failed: usize,
    pub output: String,
}

pub fn run(
    paths: &[PathBuf],
    root: &Path,
    rules_dir: Option<&Path>,
    active: &[ActiveRule],
    java_version: Option<u8>,
    allow_ignore_errors: bool,
) -> Result<TestSummary> {
    let targets = if paths.is_empty() {
        if let Some(dir) = rules_dir.filter(|d| d.is_dir()) {
            vec![dir.to_path_buf()]
        } else {
            let legacy_dir = root.join(".javalint").join("rules");
            if legacy_dir.is_dir() {
                vec![legacy_dir]
            } else {
                vec![root.to_path_buf()]
            }
        }
    } else {
        paths.to_vec()
    };

    let files = discover::java_files(&targets)?;
    if files.is_empty() {
        bail!("no .java rule test files found under the given targets");
    }

    let mut parser = new_parser();
    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut output = String::new();

    for file in &files {
        let source = SourceFile::read(file)?;
        let parsed = parse_with(&mut parser, &source);
        let symbols = Symbols::collect(parsed.tree.root_node(), &source.text);
        let suppressions = Suppressions::parse(&source);

        let (scoped_rules, expected) = parse_annotations(&source);
        let rel_path = file.strip_prefix(root).unwrap_or(file);

        let mut diagnostics: Vec<Diagnostic> = Vec::new();
        rules::check_file(
            active,
            rel_path,
            &source,
            &parsed,
            &symbols,
            java_version,
            &mut diagnostics,
        );
        diagnostics.retain(|d| !suppressions.is_suppressed(d, allow_ignore_errors));

        // Filter to scoped rules if `// rule: ...` header is present.
        if !scoped_rules.is_empty() {
            diagnostics.retain(|d| scoped_rules.contains(&d.rule));
        }

        let mut actual: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
        for diag in diagnostics {
            actual.entry(diag.line).or_default().insert(diag.rule);
        }

        let mut file_errors = Vec::new();
        let all_lines: BTreeSet<usize> = expected.keys().chain(actual.keys()).copied().collect();

        for line in all_lines {
            let exp = expected.get(&line).cloned().unwrap_or_default();
            let act = actual.get(&line).cloned().unwrap_or_default();
            for missing in exp.difference(&act) {
                file_errors.push(format!(
                    "  line {line}: expected [{missing}], but rule did not fire"
                ));
            }
            for unexpected in act.difference(&exp) {
                file_errors.push(format!(
                    "  line {line}: unexpected [{unexpected}] (not annotated with // expect: {unexpected})"
                ));
            }
        }

        let display = rel_path.display();
        if file_errors.is_empty() {
            passed += 1;
            output.push_str(&format!("PASS {display}\n"));
        } else {
            failed += 1;
            output.push_str(&format!("FAIL {display}\n"));
            for err in file_errors {
                output.push_str(&err);
                output.push('\n');
            }
        }
    }

    output.push_str(&format!(
        "\nRule tests: {passed} passed, {failed} failed ({} total)\n",
        files.len()
    ));

    Ok(TestSummary { failed, output })
}

fn parse_annotations(source: &SourceFile) -> (BTreeSet<String>, BTreeMap<usize, BTreeSet<String>>) {
    let mut scoped_rules = BTreeSet::new();
    let mut expected: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();

    for line_num in 1..=source.line_count() {
        let line = source.line_text(line_num);
        let Some(idx) = find_line_comment(line) else {
            continue;
        };
        let comment = line[idx + 2..].trim();
        if let Some(rest) = comment.strip_prefix("rule:") {
            for id in rest
                .split([',', ' ', '\t'])
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                scoped_rules.insert(id.to_string());
            }
        } else if let Some(rest) = comment.strip_prefix("expect:") {
            let ids_part = rest.split("--").next().unwrap_or(rest);
            let entry = expected.entry(line_num).or_default();
            for id in ids_part
                .split([',', ' ', '\t'])
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                entry.insert(id.to_string());
            }
        }
    }

    (scoped_rules, expected)
}
