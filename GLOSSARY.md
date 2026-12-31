# Glossary

## Compile Phase

The javac-backed stage that answers "does this code compile?". Produces
`syntax-error`, `javac-error`, `javac-warning`, and `javac-dependency`
diagnostics. _Avoid_: syntax check

## Lint Phase

The tree-sitter-backed stage that reports correctness, convention, and style
rules, including custom rules loaded from declared rule files under
`.javalint/rules/`. _Avoid_: style check, static analysis

## Rule

A named, individually configurable check. Kebab-case ids are stable across
releases. Built-in rules are compiled into the binary and all enabled by
default; custom rules are loaded from rule files declared in `[lint] rule_files`
(or inline in the config). _Avoid_: check, inspection

## Rule Kind

The `kind` field of a custom rule, selecting its analysis tier: `regex`
(line pattern), `ast` (tree-sitter query), `script` (sandboxed Lua), or a
parameterised built-in template. _Avoid_: rule type, engine, preset

## Template

A built-in analyser exposed with configurable parameters via `kind` (for
example `forbidden-call` with `names` and `receivers`). No code execution.
_Avoid_: preset, strategy

## Built-in Rules

The 27 checks compiled into the binary and enabled by default. Any rule can be
disabled or retuned via `[rules."<id>"]` in a declared rule file.
_Avoid_: default pack, preset, strategy

## Symbol Table

A same-file map of declared variable name → declared type text, built from
locals, fields, parameters, and enhanced-for variables. Backs AST `where`
type predicates and `ctx:type_of(node)` in scripts. Not full type resolution.
_Avoid_: type registry, semantic model

## Diagnostic

One finding from either phase: phase, optional file, line, column, severity,
rule id, message, and optional source excerpt hint. _Avoid_: violation,
problem, issue

## Severity

`error` (fails the run), or `warning` (reported; fails only with `--strict`).
`off` in a rule's settings disables the rule. _Avoid_: priority, level

## Config Root

The directory containing `.javalint/`, found by walking up from the first
target. Exactly one config applies per run; there is no cascading.
_Avoid_: project root

## Target

A file or directory passed on the command line. File discovery respects
`.gitignore`. _Avoid_: input, scope

## Config Root vs. Declared Rule Files

`config.toml` controls the phases and lists `[lint] rule_files` (by default
`rules/builtin.toml` for built-in rule settings and `rules/custom.toml` for
`[[rule]]` definitions). All listed paths are relative to the directory
containing the config file; rule files are loaded only when declared, never
auto-discovered. _Avoid_: rules directory auto-load, preset

## Hint

The javac source excerpt or caret line attached to a compile diagnostic.
_Avoid_: detail, note
