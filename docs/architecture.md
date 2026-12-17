# Architecture

javalint is a single Rust binary (`src/`) with two independent analysis
phases and one diagnostic stream.

```text
targets (.java paths)
        │
        ├─► discover::java_files ──► sorted, deduplicated, .gitignore-aware
        │
        ├─► compile::run ──────────► javac (one batch, temp output dir)
        │                            └─► compile diagnostics (file:line:col,
        │                                severity, rule, source excerpt)
        │
        └─► source::parse ─────────► tree-sitter-java tree
                                     └─► built-in AST rules + custom line rules
                                         └─► lint diagnostics

diagnostics ──► sort + dedup ──► text | json ──► exit code 0 / 1 / 2
```

A tool error (bad config, javac missing, invalid regex) exits `2` before any
report is produced. Otherwise the run always reports both phases' findings,
even when compilation fails.

## Why javac plus tree-sitter

- **javac** knows the language and the classpath. It catches syntax errors,
  type errors, and missing symbols — the "does this code compile?" question
  that a parser alone cannot answer.
- **tree-sitter-java** is error-tolerant and gives a stable AST for fast,
  local, syntax-level conventions. It has no dependency on JDK internals and
  works even when compilation is disabled.

The trade-off is that two frontends exist. They are deliberately kept in
separate modules: compile diagnostics are never derived from tree-sitter
error nodes, and lint rules never read javac output. With compilation enabled
the parser is only used for lint; with `--no-compile` its first error node
becomes a single `syntax-error` diagnostic.

## Compile phase details

`compile::run` passes every discovered source to `javac` in one invocation via
an argument file. Class files go to a fresh directory under the system temp
directory and are removed afterwards; the user's tree is never written to.

- `-proc:none -implicit:none` avoid annotation processing and implicit
  source generation.
- `-J-Duser.language=en -J-Duser.country=US` plus `LC_ALL=C` force English
  diagnostics, which are then parsed into structured findings.
- `compile.release`, `compile.encoding`, and `compile.classpath` come from
  config; relative classpath entries resolve against the config root.
- `ignore_missing_dependencies = true` downgrades "cannot find symbol" and
  "package does not exist" to warnings. Syntax errors are **never**
  downgraded.
- javac stdout and stderr are captured together; the line after a diagnostic
  (source excerpt, caret, symbol/location notes) becomes its `hint`.

## Lint phase details

`source::parse` produces one tree per file. `symbols::Symbols::collect` builds
a lightweight same-file declaration table (locals, fields, parameters,
enhanced-for variables). `rules::resolve` turns the strategy,
`.javalint/rules/builtin.toml`, and `.javalint/rules/custom/*.toml` into an
active rule list. Every active rule runs over the same tree and shares one
`CheckCtx` (source, root, settings, symbols).

Project rules have four tiers selected by `kind`: line `regex`, `ast`
(tree-sitter query + type/text predicates), `script` (sandboxed Lua with a
precomputed node view), and parameterised built-in templates. All tiers emit
the same `(phase, file, line, column, severity, rule, message, hint)` model,
which is sorted and deduplicated before rendering. Only `script` executes
code; it runs without `io`/`os`/`package`/`debug` libraries and under an
instruction budget.

When no `.javalint/config.toml` exists, an embedded best-practice pack is
loaded through the same loader, giving generated Java a useful baseline
without any setup. `--init` writes that pack locally so it can be tuned.

## Limits

- No incremental cache: every run compiles everything.
- No type resolution in the lint phase. The boxed-number rule infers wrapper
  types from declarations in the same file.
- No autofix, baseline, or suppression comments in this rewrite.
- A project whose dependencies are not on `compile.classpath` will produce
  javac resolution errors; configure the classpath or use
  `ignore_missing_dependencies`.

## History

The previous version was a four-crate, parser-only workspace with 44+ rules,
Lua scripts, and Checkstyle-flavoured presets. This rewrite replaced it with
a single crate, a real compilation phase, and a much smaller, explicit
rule/config model. See [ADR 0002](adr/0002-two-phase-compile-and-lint.md).
Project-defined rules later gained AST queries, sandboxed Lua scripts, and
parameterised templates; see [ADR 0003](adr/0003-three-rule-tiers.md).
