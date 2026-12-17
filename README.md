# javalint

A **compile-first** Java linter. Every run has two phases:

1. **Compile** — all discovered `.java` files go to `javac` in one batch, into
   a temporary directory. Real syntax and type errors are reported with the
   compiler's source excerpt and caret.
2. **Lint** — a tree-sitter-java parse drives built-in convention/correctness
   rules and project-local rules in `.javalint/rules/`.

```text
src/OrderService.java:66:9 error [syntax-error] ';' expected
      Order o = new Order()
                         ^
src/OrderService.java:120:9 warning [system-out-print] Use a logger instead of System.out/err.
src/OrderService.java:131:13 error [boxed-number-equality] Boxed numbers compared with ==/!=.

✖ 3 problems (2 errors, 1 warning) · checked 379 files with 7 rules
```

Unlike a parser-only linter, javalint will not tell you "no problems" for code
that cannot compile. Unlike a bare `javac` invocation, it gives you one
unified, configurable report.

**Out of the box:** even without a config file, javalint enables 10 built-in
rules and a shipped best-practice pack targeting mistakes common in generated
Java code — `String` identity comparison, boxed constructors, `Thread.sleep`,
SQL concatenation, mutable static collections, missing switch defaults and
fall-through. Running `javalint --init` materialises that pack into
`.javalint/rules/custom/best-practices.toml` so you can tune or disable each
rule. See [docs/rules.md](docs/rules.md).

## Requirements

- A JDK on `PATH` for the compile phase (`javac`). Tested with JDK 21;
  `--release` can target older Java versions.
- No JVM is needed for the lint phase itself: set `compile.enabled = false`
  (or pass `--no-compile`) to run without a JDK.

## Quick start

```bash
javalint --init                 # scaffold .javalint/ in the current directory
javalint                        # compile + lint the current directory
javalint src/main/java          # check specific targets
javalint --no-compile --strict  # parser-based lint, warnings fail too
javalint --format json          # machine-readable report
javalint rules                  # list rules and the active strategy
```

Exit codes: `0` clean, `1` errors found (or any warning with `--strict`),
`2` tool/configuration error.

## Configuration

javalint walks up from the first target to find the nearest
`.javalint/config.toml`. One config applies to the whole run; there is no
cascading.

```toml
[compile]
enabled = true
# release = "17"
encoding = "UTF-8"
classpath = ["lib/deps.jar"]
ignore_missing_dependencies = false

[lint]
preset = "recommended"          # minimal | recommended | all
rules_dir = "rules"             # relative to .javalint/
enable = []                     # extra rule ids
disable = ["line-too-long"]     # rule ids to turn off
```

The rules directory is split into built-in settings and team rules:

```text
.javalint/
├── config.toml
└── rules/
    ├── builtin.toml           # [rules.<id>] severity/options/enabled
    └── custom/
        ├── no-todo.toml       # [[rule]] entries, kind selects the tier
        └── scripts/           # Lua scripts referenced by script_path
```

Project rules support four tiers via `kind`: `regex` (line patterns), `ast`
(tree-sitter query + type predicates), `script` (sandboxed Lua), and eight
parameterised built-in templates. That means a team can add a check like
"declared `Integer` compared with `==`" without rebuilding javalint.

Full reference: [docs/configuration.md](docs/configuration.md).

## Built-in rules

| Rule | What it catches | Default | Strategies |
| --- | --- | --- | --- |
| `system-out-print` | `System.out/err.print*` instead of a logger | warning | minimal, recommended |
| `transactional-annotation` | `@Transactional` usage for boundary review | warning | minimal, recommended |
| `boxed-number-equality` | `Integer`/other wrappers compared with `==`/`!=` | error | minimal, recommended |
| `empty-catch` | Empty catch blocks | error | recommended |
| `print-stack-trace` | `printStackTrace()` instead of a logger | warning | recommended |
| `hardcoded-credential` | String literals assigned to password/secret/token names | error | recommended |
| `line-too-long` | Lines over `max` characters (default 120) | warning | recommended |
| `switch-without-default` | Switch without a default branch | warning | recommended |
| `switch-fallthrough` | Case that falls through to the next case | warning | recommended |
| `mutable-static-field` | Non-final static collection field | warning | recommended |
| `todo-comment` | TODO/FIXME comments | warning | all |

Details, options, and custom-rule syntax: [docs/rules.md](docs/rules.md).

## How the two phases differ

- javac is authoritative for compilation. Its diagnostics keep their file,
  line, and source excerpt; javalint forces English diagnostics so parsing is
  locale-independent.
- The lint phase is syntax-level. `boxed-number-equality` tracks declared
  local/field/parameter types, but there is no full type resolution or
  cross-file analysis.
- Parse errors are reported as `syntax-error` when the compile phase is off;
  with javac enabled, its diagnostics are the single source of truth.
- Files that cannot be read as UTF-8 are reported to stderr and skipped.

## Development

```bash
cargo test --workspace
cargo clippy --all-targets -- -D warnings
cargo fmt --all --check
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for adding rules and
[docs/architecture.md](docs/architecture.md) for the design.

## License

MIT
