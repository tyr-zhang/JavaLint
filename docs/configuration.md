# Configuration

## Simple two-part model: Default Rules + Custom Rules

Run `javalint --init` in the project root to scaffold `.javalint/`:

```text
.javalint/
├── config.toml          # Global settings, java_version, [rules.*] overrides, and optional inline [[rule]]
└── rules/               # Any *.toml file here is auto-loaded as custom rules
    └── custom.toml      # Created by `javalint --init`; add more *.toml files freely
```

*(You can also place a single `javalint.toml` directly in the project root, or pass any standalone file with `-c / --config <file>`.)*

## Scaffolding (`--init`)

```bash
javalint --init                     # scaffold .javalint/ in current directory (2 files)
javalint --init path/to/project     # scaffold .javalint/ in a target directory
javalint --init --force [dir]       # overwrite scaffold files (keeps your other rules/*.toml)
```

## `.javalint/config.toml`

```toml
# Optional: target Java version (8 | 11 | 17 | 21; auto-detected from pom.xml / build.gradle if omitted)
java_version = 17

[lint]
preset = "recommended"              # minimal | recommended | all
default_rules = true                # built-in Java best-practice pack
enable = []                         # extra rule ids to turn on
disable = []                        # rule ids to turn off
allow_ignore_errors = false         # set true to allow suppressing error-level rules

# Optional javac compilation check:
[compile]
enabled = false                     # true (or --compile): also run javac in a temp dir
# release = "17"
encoding = "UTF-8"
classpath = []
ignore_missing_dependencies = false

# Per-rule overrides:
[rules."line-too-long"]
severity = "warning"
options = { max = 100 }

[rules."default-thread-sleep"]
enabled = false

# Optional inline custom rules right inside config.toml:
# [[rule]]
# id = "no-self-eq"
# kind = "pattern"
# pattern = "$X == $X"
# severity = "error"
# message = "Self comparison on $X."
```

*(Legacy `.javalint/rules/builtin.toml` and `.javalint/rules/custom/*.toml` remain supported for backwards compatibility.)*

## Precedence (strongest to weakest)

1. `lint.disable`, `[rules."<id>"].enabled = false`, or `severity = "off"` — always off.
2. `lint.enable` or `[rules."<id>"].enabled = true` — always on.
3. `lint.preset` membership + `lint.default_rules` — default rules on by default.
4. Custom `[[rule]]` entries in `config.toml` and `.javalint/rules/*.toml` — on by default unless disabled (a custom rule with the same `id` as a `default-*` rule overrides it).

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
