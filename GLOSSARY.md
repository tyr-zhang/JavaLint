# JavaLint

A Java linter written in Rust: it parses Java source and reports violations of configurable rules. Positioned as an open-source product combining the two rule families familiar from Checkstyle (style/convention checking) and PMD (defect/design checking).

## Language

**Rule**:
The unit of checking: a named, individually configurable analysis that inspects Java source and reports zero or more violations. Identifiers are kebab-case (e.g. `empty-catch`).
_Avoid_: Check (Checkstyle vocabulary), inspection, linter rule

**Category**:
A grouping of rules by purpose. The categories are `naming`, `style`, `design`, `errorprone`, `unused`, `security`, and `custom`. The first five preserve the Checkstyle-vs-PMD flavor of the two rule families; `security` holds vulnerability-pattern rules; `custom` holds team-defined regex rules loaded from `.javalint/rules/`. Categories are not a 1:1 mapping to any external tool.
_Avoid_: rule set, family, group

**Violation**:
A single finding: one rule failing at one source location (file, line, column) with a message.
_Avoid_: problem, issue, diagnostic, finding, error

**Severity**:
A rule's configured weight: `error`, `warning`, or `off`. `off` disables the rule entirely.
_Avoid_: priority, level

**Suppression**:
An in-source comment that silences violations: line-level (`// javalint-disable-next-line [rule-id...]`) or file-level (`/* javalint-disable-file */`).
_Avoid_: exclude, ignore comment, noqa

**Config Root**:
The nearest ancestor directory containing a `.javalint/` directory, discovered by walking upward from each target. Exactly one configuration applies per run; there is no per-directory cascading.
_Avoid_: project root, home directory

**Target**:
A file or directory passed on the command line to be checked. Within targets, file selection respects `.gitignore`.
_Avoid_: input, path, scope

**Preset**:
A named, shipped bundle of rule selections that a config can enable wholesale. v1 ships exactly one: `recommended`.
_Avoid_: profile, ruleset (PMD vocabulary), suite

**Parse Error**:
A target file's failure to parse fully. Reported as a `syntax-error` violation at the first error location; the run continues on the partial tree rather than aborting.
_Avoid_: compile error, invalid file
