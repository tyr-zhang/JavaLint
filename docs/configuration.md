# Configuration

## Discovery

javalint walks up from the first target (or the current directory) looking for
`.javalint/config.toml`. The nearest one wins for the entire run; nested configs
do not cascade. If none is found, built-in defaults apply: instant AST lint
(`compile.enabled = false`), `recommended` preset, plus the shipped
best-practice pack.

`javalint --init` scaffolds `.javalint/config.toml`,
`.javalint/rules/builtin.toml`, `.javalint/rules/custom/README.md`, and — when
creating a new config — `.javalint/rules/custom/best-practices.toml`. It never
overwrites existing files.

## `config.toml`

```toml
[compile]
enabled = false                      # true: also run javac in a temporary directory
# release = "17"                     # passed to javac --release
encoding = "UTF-8"
classpath = ["lib/deps.jar", "build/classes"]
ignore_missing_dependencies = false

[lint]
preset = "recommended"               # minimal | recommended | all
rules_dir = "rules"                  # relative to .javalint/
enable = ["todo-comment"]            # add rules outside the preset
disable = ["line-too-long"]          # remove rules from any source
allow_ignore_errors = false          # set true to allow suppressing error-level rules
```

CLI flags override config for a single run:
- `--compile` / `--no-compile` toggle the `javac` phase.
- `--strict` makes warnings exit `1`.
- `--format text | compact | json` selects output rendering (`compact` emits one line per finding with `| fix:` for AI coding agents).

## `rules/builtin.toml`

Override severity, options, or enabled state for built-in **and** custom rules:

```toml
[rules."line-too-long"]
severity = "warning"                 # error | warning | off
options = { max = 100 }

[rules."default-thread-sleep"]
enabled = false
```

Precedence (strongest to weakest):
1. `lint.disable`, `enabled = false`, or `severity = "off"` — always off.
2. `lint.enable`, `enabled = true` — always on.
3. `lint.preset` membership — on by default.
4. Custom rules in `rules/custom/` — on by default unless disabled.

## Inline suppressions

Suppress specific warnings on the same line or the immediately following line:

```java
// javalint:ignore system-out-print -- intentional CLI output
System.out.println("done");
System.out.println("ok"); // javalint:ignore system-out-print
```

- `// javalint:ignore-all` suppresses all eligible rules on the target line.
- By default (`allow_ignore_errors = false`), `severity = "error"` rules cannot
  be silenced by inline comments, preventing AI agents from bypassing hard gates.
