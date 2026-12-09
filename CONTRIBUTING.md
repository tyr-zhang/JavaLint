# Contributing to javalint

## Adding a rule

1. Create a module under `crates/javalint-rules/src/<category>/<rule_name>.rs`
   (category is one of `naming`, `style`, `design`, `errorprone`, `unused`).
2. The rule struct implements `Rule` with three things:
   - `rule_meta!` declaring a kebab-case `id`, the category, the default
     severity, a one-line description, and a `DOCS` const.
   - a `pass()`: `Pass::Nodes(&[...])` for node-kind subscriptions, or
     `Pass::File` for whole-file rules.
   - a `check()` returning `Vec<RawFinding>` (byte range + message).
3. The `DOCS` const is the single source of truth for the rule's
   documentation page: it must contain a short rationale and ❌ Bad /
   ✅ Good code examples. Run `javalint gen-docs docs/rules` to regenerate
   pages after edits.
4. Add test cases in `crates/javalint-rules/tests/<category>.rs`: at least
   one clean source and one flagging source, asserting the exact rule id
   (and line where meaningful). Every rule must have docs + tests — PRs
   adding rules without both are rejected.

## Quality gates (all must pass before merge)

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
```

## Conventions

- Rule IDs are kebab-case and category-independent (e.g. `empty-catch`).
- Rule IDs never change once released; deprecate instead.
- Rules are syntax-level only: no type resolution, no cross-file analysis
  (see `docs/adr/0001-tree-sitter-java-syntax-level.md`). If a rule needs
  type information, it does not belong in javalint v1.
- Rules must not read the filesystem, environment, or network.
- Prefer false negatives over false positives: a flagged violation must be
  worth a human's time.

## tree-sitter-java gotchas

See `crates/javalint-rules/src/util.rs` and existing rules for the known
quirks: interface fields are `constant_declaration`, `modifiers` is not a
named field on declarations, keyword tokens are anonymous children, and
`catch_clause`'s block should be located by child kind.
