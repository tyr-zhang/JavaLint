# ADR 0002: two phases — compile with javac, lint with tree-sitter

- Status: accepted
- Date: 2026-12-17
- Supersedes: the parser-only frontend described in the previous design

## Context

The previous javalint reported `syntax-error` from tree-sitter error nodes and
claimed to check "compilation". A tree-sitter parse cannot resolve symbols,
types, or method signatures: code with a missing class, an invalid override,
or a type mismatch was reported as clean.

Users expect a Java linter to answer two separate questions:

1. Does this code compile?
2. Does this code follow the project's conventions?

A single frontend cannot answer both well. Using javac alone gives accurate
compilation but no configurable convention rules with per-line severities and
project-local rule files. Using tree-sitter alone gives fast, tolerant syntax
checks but no compilation truth.

## Decision

Every run has two phases with one unified diagnostic stream:

- `compile::run` invokes `javac` once for all discovered sources, writing
  class files to a temporary directory. Its diagnostics are parsed into
  findings carrying severity, rule id, source location, and hint.
- `source::parse` builds a tree-sitter-java tree for each file and runs
  built-in AST rules plus project-local regex rules.

The phases are independent: a compile failure does not stop linting, and
`--no-compile` / `compile.enabled = false` run the lint phase alone. In that
mode the parser's first error node is reported as `syntax-error`. With javac
enabled, only javac produces compile diagnostics, so there is no duplicate
syntax error.

Configuration lives in `.javalint/config.toml` with rule settings and custom
rules under `.javalint/rules/`. The rewrite is a single Rust crate; the old
four-crate workspace, Checkstyle/Lua rule manifests, and generated rule pages
were removed.

## Consequences

- A JDK is required for the default run. This is documented, and the compile
  phase can be disabled explicitly.
- Projects with external dependencies need `compile.classpath`, or
  `ignore_missing_dependencies = true` to treat resolution failures as
  warnings. Syntax errors are never downgraded.
- Running javac makes a full run slower than a parse-only linter, and there is
  no cache.
- Lint rules remain syntax-level; the boxed-number rule's declared-type
  tracking is explicitly documented as a heuristic.
- Both phases share one output model, so text/JSON reports and exit codes stay
  consistent regardless of which phase produced a finding.
