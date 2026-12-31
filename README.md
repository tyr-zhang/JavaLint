# javalint

A fast, Java-focused linter built for **AI Coding Agents** and Java teams.

- **Instant by default:** parses Java with `tree-sitter-java` in parallel (no JVM startup, no Maven/Gradle classpath required) and outputs token-efficient findings with remediation hints (`--format compact`).
- **Simple Java-native custom rules:** declare rule files in `[lint] rule_files` of `.javalint/config.toml` (default: `rules/builtin.toml` and `rules/custom.toml`), or write `[[rule]]` inline in the config, using **Semgrep-style Java patterns** (`$A == $B`, `Thread.sleep($...)`) or **declarative Java rules** (`target = "method"`, `has_annotation`, `modifiers`) — no tree-sitter syntax or scripting required.
- **Built-in rule testing:** verify custom rules against positive/negative `.java` fixtures with `javalint test`.
- **Optional `javac` compilation:** pass `--compile` (or set `compile.enabled = true`) when you also want real compiler diagnostics in one unified report.

```text
src/OrderService.java:14:9 error [string-equality] Compare strings with equals(), not ==/!=. | fix: Use Objects.equals(a, b) or a.equals(b).
src/OrderService.java:19:5 error [private-spring-aop] @Transactional/@Async/@Cacheable on a `private` method is silently ignored by Spring AOP proxies. | fix: Remove `private` (make the method public/non-final) or move @Transactional to a Spring bean method.
src/OrderService.java:25:9 warning [system-out-print] Use a logger instead of System.out/err. | fix: Replace with SLF4J/Logger call (e.g. log.info(...)).
```

## Installation

Install the prebuilt binary from [GitHub Releases](https://github.com/tyr-zhang/JavaLint/releases) (macOS arm64/x86_64, Linux x86_64):

```bash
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

Or install from GitHub source via Cargo:

```bash
cargo install --git https://github.com/tyr-zhang/JavaLint.git
```

## Quick start

```bash
javalint --init [dir]                   # scaffold .javalint/ (config.toml, rules/builtin.toml, rules/custom.toml)
javalint -c my-lint.toml src/           # run with a user-created standalone config file
javalint --ignore-tests src/            # skip test files (`src/test/**`, `*Test.java`, etc.)
javalint --exclude "**/generated/**"    # exclude files matching glob pattern(s)
javalint src/                           # instant AST lint (default, no JDK required)
javalint --format compact src/          # one-line-per-finding output for AI agents
javalint --format json src/             # machine-readable report (includes `fix`)
javalint --compile src/                 # also run javac in a temporary directory
javalint --strict src/                  # fail on warnings as well as errors
javalint rules                          # list built-in and project-local rules
javalint test                           # run rule unit tests (`// expect: <rule-id>`)
javalint ast src/OrderService.java      # inspect the Java AST when authoring rules
```

Exit codes: `0` clean, `1` errors found (or any warning with `--strict`), `2` tool/configuration error.

## Try the demos

Five self-contained sample projects live under `demo/`:

- `demo/01-quickstart/` — all 27 built-in rules enabled by default with an explicit `rule_files` scaffold:
  ```bash
  javalint --format compact demo/01-quickstart
  ```
- `demo/02-custom-rules/` — custom `pattern` & `java` rules, `exclude` globs for tests, `fix` interpolation, inline suppressions, and `javalint test` fixtures:
  ```bash
  javalint --format compact demo/02-custom-rules/src
  javalint test demo/02-custom-rules/.javalint/rules
  ```
- `demo/03-compile-check/` — two-phase `javac` compile + lint mode:
  ```bash
  javalint demo/03-compile-check
  ```
- `demo/04-ceb-framework/` — CEB-Framework ruleset (`@InnerApi`/`@OuterApi` boundaries, `TxHelper` preference, `CebException`, `JsonHelper`, anti-HSG import guard):
  ```bash
  javalint --format compact demo/04-ceb-framework/src
  javalint test demo/04-ceb-framework/.javalint/rules
  ```
- `demo/05-hsg-framework/` — HSG-Framework ruleset (`@Entrance` on `@PostMapping`, `@Transactional` `rollbackFor` & no-Feign-in-tx, `@Async` visibility, `KontException`, anti-CEB import guard):
  ```bash
  javalint --format compact demo/05-hsg-framework/src
  javalint test demo/05-hsg-framework/.javalint/rules
  ```

## Configuration and custom rules in 10 seconds

`javalint --init` creates three files:

```text
.javalint/
├── config.toml          # global settings + [lint] rule_files
└── rules/
    ├── builtin.toml     # all 27 built-in rules explicitly configured ([rules."<id>"])
    └── custom.toml      # custom [[rule]] definitions
```

`rule_files` lists the files to load in order (relative to the config file's directory). Adding a new file requires adding its path there — files are **not** auto-discovered:

```toml
[lint]
rule_files = [
  "rules/builtin.toml",
  "rules/custom.toml",
]
```

Declare `[[rule]]` entries in `custom.toml` (or inline in `config.toml`). Every rule supports optional `fix`, `paths`, `exclude`, and `min_java`/`max_java`.

**1. Java code pattern matching (`kind = "pattern"`):**

```toml
[[rule]]
id = "no-string-equality"
kind = "pattern"
patterns = ["$A == $B", "$A != $B"]
where = { A_type = ["String"], B_not_text = "null" }
exclude = ["**/test/**", "**/*Test.java"]
severity = "error"
message = "Compare String $A with equals(), not ==/!=."
fix = "Use Objects.equals($A, $B)."
```

**2. Declarative Java rules (`kind = "java"`):**

```toml
[[rule]]
id = "no-private-transactional"
kind = "java"
target = "method"
has_annotation = ["Transactional"]
modifiers = ["private"]
severity = "error"
message = "@Transactional on a private method is ignored by Spring AOP."
fix = "Make the method public or move transactional logic to another Spring bean."
```

`regex`, parameterised templates, raw tree-sitter `ast` queries, and sandboxed Lua 5.4 `script` rules are also supported. See [docs/rules.md](docs/rules.md) and [docs/configuration.md](docs/configuration.md).

## Built-in rules (all 27 enabled by default)

There are no presets or strategies: all 27 built-in rules are explicitly configured with `enabled = true` and their default `severity` in `.javalint/rules/builtin.toml` (and enabled by default even without a config). Disable or retune any rule via `[rules."<id>"]` in that file or inline in `.javalint/config.toml` (inline wins over declared files; later `rule_files` win over earlier ones):

```toml
[rules."line-too-long"]
enabled = false           # or severity = "off"; or severity = "error", options = { max = 120 }
```

Removed keys (`preset`, `default_rules`, `rules_dir`, `enable`, `disable`), unknown rule ids, and invalid severities are tool errors (exit `2`). `javalint test` discovers `.test.java` fixtures in the directories of declared `rule_files`.

| Rule | What it catches | Default |
| --- | --- | --- |
| `string-equality` | `String` compared with `==`/`!=` | error |
| `boxed-number-equality` | `Integer`/boxed wrappers compared with `==`/`!=` | error |
| `self-comparison` | `x == x`, `x.equals(x)`, `Objects.equals(x, x)`, `x = x` | error |
| `bigdecimal-double-constructor` | `new BigDecimal(0.1)` / `double` precision loss | error |
| `bigdecimal-equals` | `BigDecimal.equals()` scale pitfall (`1.0 != 1.00`) | error |
| `bigdecimal-ignored-result` | Discarded result of an immutable `BigDecimal` operation | error |
| `bigdecimal-divide-without-rounding` | Proven non-terminating `BigDecimal.divide()` without rounding (`ArithmeticException`) | error |
| `division-by-zero` | Statically proven integer zero divisor or `BigDecimal.divide()` by zero | error |
| `integer-overflow` | Statically proven `int`/`long` overflow (silent wrap-around) | error |
| `empty-catch` | Empty catch blocks silently swallowing exceptions | error |
| `return-in-finally` | `return`/`throw` in `finally` discarding `try`/`catch` exceptions | error |
| `exception-lost` | Rethrowing a new exception inside `catch` without passing the original cause | error |
| `switch-fallthrough` | Switch case missing `break`/`return`/`throw` | error |
| `collection-remove-in-foreach` | Mutating a collection inside its own `for-each` loop (`ConcurrentModificationException`) | error |
| `equals-without-hashcode` | Overriding `equals()` without `hashCode()` (or vice versa) | error |
| `inverted-null-check` | `x == null && x.foo()` or `x != null \|\| x.foo()` (`NullPointerException`) | error |
| `nullable-unboxing` | Unboxing a wrapper statically proven `null` or `@Nullable` (`NullPointerException`) | error |
| `private-spring-aop` | `@Transactional`/`@Async`/`@Cacheable` on `private`/`static`/`final` methods | error |
| `mutable-static-field` | Non-final static mutable collection shared across threads | warning |
| `java-version-feature` | Java 9–17 syntax/APIs newer than target `java_version` | error |
| `hardcoded-credential` | Hardcoded string literal assigned to password/secret/token names | error |
| `switch-without-default` | Switch block without a `default` branch | warning |
| `system-out-print` | `System.out.*` / `System.err.*` print calls | warning |
| `transactional-annotation` | `@Transactional` usage for transaction-boundary review | warning |
| `print-stack-trace` | Direct `Throwable.printStackTrace()` calls | warning |
| `line-too-long` | Lines over `max` (default 120) | warning |
| `todo-comment` | `TODO`/`FIXME` comments | warning |

## AI Agent Skill

A ready-to-use Agent Skill lives in `skills/javalint/` (`SKILL.md` + `references/`).

## Development

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
```

See [CONTRIBUTING.md](CONTRIBUTING.md) and [docs/architecture.md](docs/architecture.md).

## License

MIT
