# ADR 0003: three tiers of project-defined rules

- Status: superseded by [ADR 0005](0005-explicit-rule-files.md)
- Date: 2026-12-17
- Follow-up to [ADR 0002](0002-two-phase-compile-and-lint.md)

## Context

After the v2 rewrite, project-defined rules were line regexes only. A regex
cannot see declarations, scopes, or AST structure, so a team could not write
a check like "a variable declared `Integer` must not be compared with `==`"
without changing javalint's source. That pushed every non-trivial convention
into the binary and made the local rules directory nearly useless for real
codebase conventions.

## Decision

Every `[[rule]]` entry in `.javalint/rules/custom/*.toml` has a `kind` that
selects one of three tiers, plus a family of parameterised built-in analysers:

1. `kind = "regex"` (default): a Rust regex matched per source line. Cheap and
   ideal for textual conventions.
2. `kind = "ast"`: a tree-sitter query with named captures, plus declarative
   `where` predicates (`<capture>_type`, `_not_type`, `_text`). The type
   predicate reads a lightweight same-file declaration table, so `Integer == 1`
   is expressible without executing code.
3. `kind = "script"`: a sandboxed Lua 5.4 script that defines `check(ctx)`.
   The context exposes precomputed AST node tables, declared types, source
   lines, and a `report` function. Only `coroutine`, `table`, `string`, and
   `math` libraries are available; an instruction budget bounds execution;
   failures are reported to stderr and never abort the run.

Additionally, `kind` may name a parameterised built-in analyser:
`typed-equality`, `forbidden-annotation`, `forbidden-call`,
`hardcoded-literal`, `line-length`, `node-length`, `naming`, and `empty-block`.
These cover common cases declaratively with no script code.

## Consequences

- Users can add structural and type-aware rules without rebuilding javalint.
- Regex and template rules remain data-only; only `script` executes code, and
  it runs in a restricted VM with a bounded AST view.
- The declaration table is intentionally same-file and syntax-level. It is
  not full type resolution, and both rules and docs state this.
- Across files, configuration and severity handling are unchanged: all custom
  rules are active by default and can be disabled or retuned in
  `builtin.toml` / `config.toml`.
- Three rule implementations must be maintained, but they share one loader,
  one diagnostic model, and one settings/severity path.
