# Configuration

## Single model: all built-in rules + explicitly declared rule files

There are no presets or strategies: all 27 built-in rules are enabled by default. Project-specific overrides and custom rules live in rule files declared in `[lint] rule_files`.

Run `javalint --init` in the project root to scaffold `.javalint/`:

```text
.javalint/
├── config.toml          # Global settings + [lint] rule_files (explicit list)
└── rules/
    ├── builtin.toml     # All 27 built-in rules explicitly configured ([rules."<id>"])
    └── custom.toml      # Custom rule definitions ([[rule]])
```

*(You can also place a single `javalint.toml` directly in the project root, or pass any standalone file with `-c / --config <file>`. `rule_files` paths resolve relative to the directory containing that config file.)*

## Scaffolding (`--init`)

```bash
javalint --init                     # scaffold .javalint/ in current directory (3 files)
javalint --init path/to/project     # scaffold .javalint/ in a target directory
javalint --init --force [dir]       # overwrite scaffold files (keeps your other rule files)
```

## `.javalint/config.toml`

```toml
# Optional: target Java version (8 | 11 | 17 | 21; auto-detected from pom.xml / build.gradle if omitted)
java_version = 17

[lint]
rule_files = [
  "rules/builtin.toml",   # all 27 built-in rules explicitly configured
  "rules/custom.toml",    # custom [[rule]] definitions
]
ignore_tests = false        # set true (or pass --ignore-tests) to skip test code
exclude = []                # global exclude globs (e.g. ["**/generated/**"])
allow_ignore_errors = false # set true to allow suppressing error-level rules

# Optional javac compilation check:
[compile]
enabled = false             # true (or --compile): also run javac in a temp dir
# release = "17"
encoding = "UTF-8"
classpath = []
ignore_missing_dependencies = false

# Optional inline overrides / custom rules supplement declared rule files:
# [rules."line-too-long"]
# severity = "warning"
# options = { max = 100 }
#
# [[rule]]
# id = "no-self-eq"
# kind = "pattern"
# pattern = "$X == $X"
# severity = "error"
# message = "Self comparison on $X."
```

### Declaring rule files

- `rule_files` is a list of paths loaded in **listed order** (missing files are skipped so zero-config runs work). Each file may contain `[rules."<id>"]` overrides, `[[rule]]` custom rules, or both.
- **No auto-discovery:** adding a new file such as `.javalint/rules/team.toml` requires adding `"rules/team.toml"` to `rule_files`.
- Relative paths resolve against the config file's directory (`config_dir`). For `-c team-lint.toml`, `"extra-rules/date.toml"` resolves to `extra-rules/date.toml` next to `team-lint.toml`.
- `script_path` in a custom rule resolves relative to the **rule file** that declares it.
- Unknown config keys (such as removed `preset`, `default_rules`, `rules_dir`, `enable`, `disable`) and unknown rule ids in `[rules.*]` are tool errors (exit 2).

## `.javalint/rules/builtin.toml`

`builtin.toml` explicitly lists all 27 built-in rules with `enabled = true` and their default `severity` (plus `options` for parameterised rules). Edit `[rules."<id>"]` to disable or retune any rule:

```toml
[rules."line-too-long"]
enabled = false           # equivalent: severity = "off"

[rules."system-out-print"]
severity = "error"

[rules."boxed-number-equality"]
options = { types = ["Integer", "Long"] }
```

Run `javalint rules` to list every built-in rule id and the active rules in the current project.

## Precedence (strongest to weakest)

1. `[rules."<id>"].enabled = false` or `severity = "off"` — rule disabled (in inline config or any declared rule file).
2. Inline `[rules.*]` in `config.toml` — overrides declared rule files.
3. Later entries in `rule_files` — override earlier ones for the same id.
4. All built-in rules and all declared/inline `[[rule]]` custom rules — enabled by default.

Invalid severity values (anything other than `error`, `warning`, `off`) and unknown rule ids are reported as exit-2 tool errors.

## Inline suppressions

Suppress specific warnings on the same line or the immediately following line:

```java
// javalint:ignore system-out-print -- intentional CLI output
System.out.println("done");
System.out.println("ok"); // javalint:ignore system-out-print
```

- `// javalint:ignore-all` suppresses all eligible rules on the target line.
- By default (`allow_ignore_errors = false`), `severity = "error"` rules cannot
  be silenced by inline comments.
