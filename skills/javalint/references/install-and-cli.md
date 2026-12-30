# Installation, CLI, and Configuration

## Installation

Install the prebuilt binary from [GitHub Releases](https://github.com/tyr-zhang/JavaLint/releases) (no Rust toolchain required):

```bash
# Detect target triple (macOS arm64/x86_64 or Linux x86_64)
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64)  TARGET="aarch64-apple-darwin" ;;
  Darwin-x86_64) TARGET="x86_64-apple-darwin" ;;
  Linux-x86_64)  TARGET="x86_64-unknown-linux-gnu" ;;
  *) echo "Unsupported platform: $(uname -s)-$(uname -m)"; exit 1 ;;
esac

TAG=$(curl -fsSL https://api.github.com/repos/tyr-zhang/JavaLint/releases/latest | sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p')
ARCHIVE="javalint-${TAG}-${TARGET}.tar.gz"
curl -fsSL "https://github.com/tyr-zhang/JavaLint/releases/download/${TAG}/${ARCHIVE}" -o "/tmp/${ARCHIVE}"
tar -xzf "/tmp/${ARCHIVE}" -C /tmp
mkdir -p "$HOME/.local/bin"
install -m 755 "/tmp/javalint-${TAG}-${TARGET}/javalint" "$HOME/.local/bin/javalint"
```

Or install from GitHub source with Cargo:

```bash
cargo install --git https://github.com/tyr-zhang/JavaLint.git
```

Verify installation:

```bash
javalint --version
```

## CLI Usage

```bash
javalint --format compact <paths>   # Token-efficient one-line output with `| fix:`
javalint <paths>                    # Human-readable text output
javalint --format json <paths>      # Machine-readable JSON output
javalint --strict <paths>           # Treat warnings as failures (exit 1)
javalint --compile <paths>          # Also run javac in a temp dir (requires JDK + classpath)
javalint --no-compile <paths>       # Force parser-only lint even if config enables compile
javalint --init                     # Scaffold `.javalint/` in the current directory
javalint rules                      # List active built-in and custom rules
javalint test [paths...]            # Run rule unit tests annotated with `// expect:`
javalint ast <file.java>            # Print tree-sitter-java AST for rule authoring
```

Exit codes: `0` clean, `1` lint/compile findings, `2` configuration or tool error.

## Project Configuration (`.javalint/config.toml`)

`javalint` walks up from the target path to find the nearest `.javalint/config.toml`:

```toml
[compile]
enabled = false                     # Default off for fast agent loops
# release = "17"
encoding = "UTF-8"
classpath = []
ignore_missing_dependencies = false

[lint]
preset = "recommended"              # minimal | recommended | all
rules_dir = "rules"
enable = []
disable = []
allow_ignore_errors = false         # Set true to allow suppressing severity = "error"
```

Per-rule severity and option overrides live in `.javalint/rules/builtin.toml`:

```toml
[rules."line-too-long"]
severity = "warning"
options = { max = 100 }

[rules."default-thread-sleep"]
enabled = false
```

## Inline Suppressions

Place at end-of-line or on the line immediately before the finding:

```java
// javalint:ignore system-out-print -- CLI entrypoint
System.out.println("ready");
System.out.println("ok"); // javalint:ignore system-out-print
```

- `// javalint:ignore-all` suppresses all eligible rules on the target line.
- Rules with `severity = "error"` are not suppressed unless `lint.allow_ignore_errors = true`.
