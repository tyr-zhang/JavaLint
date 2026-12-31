# ADR 0004: default best-practice pack for generated Java

- Status: superseded by [ADR 0005](0005-explicit-rule-files.md)
- Date: 2026-12-17
- Context: [ADR 0003](0003-three-rule-tiers.md)

## Context

Running javalint in a repository with no `.javalint/` directory previously
enabled only the `recommended` built-ins. That was a reasonable lint baseline,
but AI-generated Java has a recurring set of mistakes that a generic rule set
did not cover: `String` compared with `==`, deprecated boxed constructors,
`Thread.sleep`, SQL built with `+`, mutable static collections, missing switch
defaults, and fall-through cases. Users had to discover and configure these
themselves, which defeats an out-of-the-box tool.

## Decision

Ship a curated default rule pack, embedded in the binary and expressed in the
same TOML format as project rules:

- It is loaded **only** when no `.javalint/config.toml` is discovered. An
  explicit project config replaces it; javalint never injects hidden rules into
  a configured project.
- `javalint --init` writes the pack to
  `.javalint/rules/custom/best-practices.toml`, preserving behaviour while
  making every rule editable and disableable by id.
- Three new built-in rules cover structural issues that do not fit the
  template tiers well: `switch-without-default`, `switch-fallthrough`, and
  `mutable-static-field`. They join the `recommended` strategy.
- A new `forbidden-constructor` template covers `new String(...)`, boxed
  constructors, `new Random()`, and generic exception types without adding
  compiled rules for each.

## Consequences

- A bare `javalint` run in any Java repository now flags the common
  generated-code mistakes above, in addition to real javac compile errors.
- Severities are deliberately conservative: string identity comparison is the
  only `error` in the pack; the rest are warnings, so `--strict` is not
  required to see them but they do not fail CI by default.
- The pack's rule ids are prefixed `default-` so project rules cannot collide
  silently; a duplicate id is a configuration error.
- Projects that want a different baseline write a config file, which disables
  the embedded pack entirely, then select presets/rules explicitly.
