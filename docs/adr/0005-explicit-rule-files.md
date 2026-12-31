# ADR 0005: explicit rule files, no presets

- Status: accepted
- Date: 2026-12-31
- Supersedes [ADR 0003](0003-three-rule-tiers.md) (strategy gating) and [ADR 0004](0004-default-best-practice-pack.md) (embedded default pack)

## Context

The `minimal` / `recommended` / `all` presets, `default_rules`, `rules_dir`
auto-discovery, legacy `rules/builtin.toml`, and embedded default pack created
multiple overlapping sources of truth. Users could not easily tell which rules
were active or where to edit them, and adding a rule file silently changed
behaviour.

## Decision

1. **No presets or strategies.** All 27 built-in rules in `BUILTIN_RULES` are
   enabled by default; `RuleMeta.presets` and `rules::presets()` are removed.
2. **Explicit `[lint] rule_files` list** in `.javalint/config.toml`, defaulting
   to `["rules/builtin.toml", "rules/custom.toml"]`, resolved relative to the
   config file's directory. Files are loaded in listed order; missing files are
   skipped; there is no directory globbing or implicit discovery.
3. **`--init` scaffolds three files:** `.javalint/config.toml`,
   `.javalint/rules/builtin.toml` (all 27 built-in rules explicitly configured via `[rules."<id>"]` with `enabled` / `severity` / `options`),
   and `.javalint/rules/custom.toml` (custom `[[rule]]` entries). Adding a new
   rule file requires adding its path to `rule_files`.
4. **Inline `[rules.*]` and `[[rule]]` in the config file remain supported** as
   a supplement, with inline `[rules.*]` taking highest precedence over declared
   rule files.
5. Unknown config keys (removed `preset`, `default_rules`, `rules_dir`, `enable`,
   `disable`), unknown rule ids in `[rules.*]`, and invalid severities are
   exit-2 tool errors instead of being silently ignored.

## Consequences

- Single, explicit list of rule sources; no hidden auto-loaded files.
- All built-in rules (including style/convention/security) fire by default;
  projects wanting a quieter AI-agent workflow disable those rules in
  `builtin.toml` with `enabled = false` or `severity = "off"`.
- `javalint test` discovers fixtures in the parent directories of declared rule
  files (falling back to the project root).
