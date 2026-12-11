# javalint

A fast Java linter written in Rust, combining the two rule families familiar
from Checkstyle (style and convention checking) and PMD (defect and design
checking). One binary, no JVM required.

```text
src/main/java/com/acme/OrderService.java
  66:37   error   Empty catch block: handle the exception or rethrow it.  empty-catch
 120:9    warning Import out of order: import java.util.List; ...         import-order

✖ 2 problems (1 error, 1 warning)
Checked 379 files with 25 rules.
```

## Why javalint

- **Fast**: a full run over a 379-file project takes ~1 second, in parallel.
- **One static binary**: no JVM, no plugin downloads, no classpath.
- **Two rule families**: style/convention (Checkstyle-flavored) and
  defect/design (PMD-flavored), unified under one configuration.
- **Error-tolerant**: files that do not parse report a `syntax-error`
  violation instead of crashing the run.

## Install

```bash
cargo install javalint        # from crates.io (once published)
# or download a prebuilt binary from GitHub Releases
```

Supported platforms: macOS (arm64, x86_64), Linux (x86_64).

## Usage

```bash
javalint                              # check the current directory
javalint src/                         # check specific targets
javalint --strict                     # fail on warnings too
javalint --format json src/           # machine-readable output
javalint --format sarif src/          # GitHub code scanning (SARIF 2.1.0)
javalint --format checkstyle src/     # Checkstyle XML for CI/IDE integration
javalint --ignore naming --select errorprone   # flag overrides
javalint rules                        # list all rules
javalint --init                       # scaffold .javalint/javalint.toml
javalint gen-docs docs/rules          # generate rule documentation pages
```

Exit codes: `0` clean (warnings allowed), `1` error-severity violations
found (or any violation with `--strict`), `2` tool error.

## Configuration

javalint discovers `.javalint/javalint.toml` by walking up from the target
path; the nearest one applies. Without a config file, the `recommended`
preset is used.

```toml
# .javalint/javalint.toml
select = ["recommended"]        # preset, category names, or rule IDs
ignore = ["line-too-long"]      # disable rules or categories

[rules.line-too-long]           # per-rule overrides and options
max = 100

[rules.empty-catch]
severity = "warning"
```

Severities are `error` (fails CI), `warning` (reported, does not fail), and
`off` (disables the rule). A non-off severity in `[rules.<id>]` enables a
rule that is not selected.

### Presets

```bash
javalint --select checkstyle src/  # quality checks: defects, complexity, dead code
javalint --select security src/    # vulnerability patterns (SpotBugs/Semgrep-style)
```

- `recommended` — every rule at its default severity
- `alibaba` — 32 rules covering the syntax-checkable items of the Alibaba
  Java Coding Guidelines (【强制】→error, 【推荐】→warning);
  see [docs/alibaba-coverage.md](docs/alibaba-coverage.md)
- `security` — 7 vulnerability patterns (hardcoded credentials, weak
  crypto, SQL injection concatenation, XXE, insecure deserialization);
  see [docs/security-coverage.md](docs/security-coverage.md)

## Suppression

```java
// javalint-disable-next-line empty-catch  (best-effort cleanup)
try {
    cleanup();
} catch (IOException e) {
}

/* javalint-disable-file */   // silences the whole file
```

## Rules

44 built-in rules in 7 categories: `naming`, `style`, `design`, `errorprone`,
`unused`, `security`, `custom` (team-defined regex rules). See [docs/rules/index.md](docs/rules/index.md) for the full list
with examples.

## Project rule manifests + Lua rules

`javalint --init` scaffolds `.javalint/` with the **real** rule manifests —
`rules/checkstyle.toml` and `rules/security.toml`, one `[[rule]]` entry per
rule with its severity. That directory is the project's source of truth:
edit severities, comment out entries, add custom regex rules (a `pattern`
field), or write full syntax-tree rules as **Lua scripts**
(`rules/*.lua` — sandboxed Lua 5.4, the script receives the file's parse
tree as tables). Manifest entries win over `select`/`ignore`, and
`javalint.toml` `[rules.<id>]` overrides win over the manifest. See
[docs/checkstyle-preset.md](docs/checkstyle-preset.md).

## Java version support

javalint parses Java 8 through Java 21 syntax (records, sealed classes,
switch patterns, text blocks, unnamed variables) with a single grammar; see
[ADR 0001](docs/adr/0001-tree-sitter-java-syntax-level.md) for the frontend
decision.

## Development

```bash
cargo test --workspace                    # run all tests
cargo clippy --all-targets -- -D warnings # lint the linter
cargo fmt --all --check                   # formatting
```

Adding a rule: one module under `crates/javalint-rules/src/<category>/`, a
`DOCS` const with bad/good examples, pass/fail test cases, and registration
in the category's `rules()` list. See `CONTRIBUTING` conventions encoded in
the existing rules.

## License

MIT
