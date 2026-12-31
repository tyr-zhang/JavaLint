# Contributing to javalint

## Adding a built-in rule

1. Add a `RuleMeta` entry to `BUILTIN_RULES` in `src/rules.rs`. Choose a
   stable kebab-case id, a category (`convention`, `correctness`, `security`,
   `style`), a default severity, and the strategies that enable it.
2. Add a check function in `src/rules/builtins.rs` and register it in
   `apply()`. Use `each_node()` for AST checks or `ctx.report_at()` for
   line-based checks. Rules receive a `CheckCtx` with the source text, the
   tree root, and the resolved settings/options.
3. Add a pass/fail integration test in `tests/integration.rs`: a Java fixture
   that is flagged and one that is clean. Include the rule id in the
   assertion.
4. Document the rule in `docs/rules.md` (id, default severity, options,
   rationale, limitations).

Rules must be syntax-level: no filesystem, environment, or network access,
no cross-file analysis. Prefer false negatives over false positives. If a
check needs full type information, it belongs in another tool.

## Adding a custom rule in your own project

No code change is needed. Add `[[rule]]` entries to a declared rule file such as
`.javalint/rules/custom.toml` (listed in `[lint] rule_files` of `.javalint/config.toml`),
or inline in the config. Set `kind` to `regex`, `ast`, `script`, or a template name;
see [docs/rules.md](docs/rules.md) for every parameter. AST rules use tree-sitter
queries and `where` predicates backed by `src/symbols.rs`; script rules are
sandboxed Lua in `src/rules/script.rs`. An invalid rule is a configuration
error (exit `2`), not a silently skipped rule.

## Quality gates

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
```

Integration tests invoke javac, so a JDK must be on `PATH`. Tests create and
remove their own temporary projects.

## Changing the compile phase

`src/compile.rs` parses javac's English diagnostics into structured findings.
If you change the javac invocation, keep these invariants:

- class files go to a temporary directory, never the user's tree;
- English diagnostics are forced via `-J-Duser.language=en`;
- syntax errors are never downgraded by `ignore_missing_dependencies`;
- the source excerpt/caret becomes the diagnostic's `hint`.

Add a unit test in `compile.rs` for any new diagnostic shape.

## Architecture

See [docs/architecture.md](docs/architecture.md),
[ADR 0002](docs/adr/0002-two-phase-compile-and-lint.md),
[ADR 0003](docs/adr/0003-three-rule-tiers.md), and
[ADR 0004](docs/adr/0004-default-best-practice-pack.md).
