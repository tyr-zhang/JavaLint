# Glossary

## Compile Phase

The javac-backed stage that answers "does this code compile?". Produces
`syntax-error`, `javac-error`, `javac-warning`, and `javac-dependency`
diagnostics. _Avoid_: syntax check

## Lint Phase

The tree-sitter-backed stage that reports convention and correctness rules,
including team-defined regex rules under `.javalint/rules/custom/`.
_Avoid_: style check, static analysis

## Rule

A named, individually configurable check. Kebab-case ids are stable across
releases. Built-in rules are compiled into the binary; custom rules are loaded
from the project's `.javalint/rules/custom/`. _Avoid_: check, inspection

## Rule Kind

The `kind` field of a custom rule, selecting its analysis tier: `regex`
(line pattern), `ast` (tree-sitter query), `script` (sandboxed Lua), or a
parameterised built-in template. _Avoid_: rule type, engine

## Template

A built-in analyser exposed with configurable parameters via `kind` (for
example `forbidden-call` with `names` and `receivers`). No code execution.
_Avoid_: preset, strategy

## Default Pack

The shipped best-practice rule set used only when a project has no
`.javalint/config.toml`. `javalint --init` materialises it under
`rules/custom/`, after which it behaves like any other project rule.
_Avoid_: global config, implicit ruleset

## Symbol Table

A same-file map of declared variable name → declared type text, built from
locals, fields, parameters, and enhanced-for variables. Backs AST `where`
type predicates and `ctx:type_of(node)` in scripts. Not full type resolution.
_Avoid_: type registry, semantic model

## Strategy

A shipped bundle that enables a set of built-in rules at once: `minimal`,
`recommended`, or `all`. _Avoid_: preset, profile, ruleset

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

## Config Root vs. Rules Directory

`config.toml` controls the phases; `rules/builtin.toml` sets severities and
options; `rules/custom/*.toml` defines project-specific line rules. All paths
are relative to the config root's `.javalint/` directory.

## Hint

The javac source excerpt or caret line attached to a compile diagnostic.
_Avoid_: detail, note
