# checkstyle preset

The `checkstyle` preset is javalint's quality-impact rule set: defects,
complexity/design limits, and dead code — deliberately excluding naming and
formatting noise.

```bash
javalint --select checkstyle src/
```

## Included families

| Family | Rules |
|---|---|
| 缺陷 (errorprone) | `empty-catch` `equals-without-hashcode` `switch-without-default` `system-out-print` `missing-override-annotation` `no-catch-runtime-exception` `throw-generic-exception` `no-print-stack-trace` `thread-pool-not-executors` `thread-create-directly` `foreach-no-add-remove` `equals-constant-first` `pojo-tostring-required` |
| 复杂度 (design) | `cyclomatic-complexity` `method-too-long` `class-too-long` `too-many-parameters` `deep-nesting` `string-concat-in-loop` `collection-initial-size` |
| 死代码 (unused) | `unused-import` `unused-local-variable` `unused-private-field` `unused-private-method` `unused-private-nested-class` |

Formatting/naming rules (indentation, import order, name conventions, ...)
still exist in the `recommended` preset but are excluded here on purpose:
this preset tracks "does the code work and stay maintainable", not "does it
look uniform".

## The `.javalint/rules/` manifest

`javalint --init` materialises the real rule set as TOML manifests — one
file per preset, one `[[rule]]` entry per rule:

```
.javalint/
├── javalint.toml          # main config (select/ignore/overrides)
└── rules/
    ├── checkstyle.toml    # 25 quality rules
    └── security.toml      # 7 vulnerability rules
```

```toml
# .javalint/rules/checkstyle.toml
[[rule]]
id = "empty-catch"
severity = "error"
```

The directory is the project's source of truth:

- edit a `severity` or comment out an entry to change/disable that rule —
  the manifest wins over `select`/`ignore` in the main config
- extend it with custom regex rules: add a `pattern` to an entry
  (`message` optional), matched line-by-line against Java sources
- `javalint.toml` `[rules.<id>]` still overrides the manifest afterwards
- suppressions work the same as for built-in rules
