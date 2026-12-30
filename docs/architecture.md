# Architecture

javalint is a single Rust binary (`src/`) designed for fast, low-token Java
linting with optional `javac` compilation.

```text
targets (.java paths)
        │
        ├─► discover::java_files ──► sorted, deduplicated, .gitignore-aware
        │
        ├─► compile::run (opt-in) ─► javac (one batch, temp output dir)
        │                            └─► compile diagnostics
        │
        └─► lint_files_parallel ───► worker threads (1 reused tree-sitter Parser/thread)
                                     ├─► symbols::Symbols (scoped lexical table + imports)
                                     ├─► rules::check_file (builtins + pattern/java/regex/ast/script/templates)
                                     └─► suppress::Suppressions (inline ignores)

diagnostics ──► sort + dedup ──► text | compact | json ──► exit code 0 / 1 / 2
```

## Lint phase (default)

- **Parallel parsing:** files are chunked across CPU cores with `std::thread::scope`,
  reusing one `tree_sitter::Parser` per worker thread.
- **Scoped symbols (`src/symbols.rs`):** builds a lexically scoped symbol table
  (class fields, method parameters, locals, `for`, `catch`, `try-with-resources`,
  `var` inference) plus `import` and `import static` resolution. Sibling methods
  with identical variable names never pollute each other.
- **Unified diagnostic model (`src/diagnostic.rs`):** every finding carries
  `(phase, file, line, column, severity, rule, message, fix, hint)` and renders
  as `text`, `compact` (one-line format for AI coding agents), or `json`.
- **Rule tiers:**
  - `pattern` (`src/rules/pattern.rs`): parses Java code templates with `$VAR`
    and `$...` via `tree-sitter-java` and performs structural AST matching with
    scoped `where` predicates and `$VAR` interpolation in `message` and `fix`.
  - `java` (`src/rules/java_rule.rs`): declarative Java-concept rules
    (`class`/`method`/`field`/`call`/`new`/`annotation`/`import`/`catch`).
  - `templates`, `regex`, `ast`, and lazy `UserData`-backed Lua 5.4 `script`
    (`src/rules/script.rs`, no depth or node count truncation).
- **Rule self-tests (`src/rule_test.rs`):** `javalint test` runs `.java`
  fixtures annotated with `// rule:` and `// expect:` against the active rule set.

## Compile phase (opt-in via `--compile` or `compile.enabled = true`)

`compile::run` invokes `javac` once into a fresh temporary directory with
English diagnostics forced (`LC_ALL=C`, `-J-Duser.language=en`). Syntax errors
are never downgraded by `ignore_missing_dependencies`. When compilation is off
(the default), tree-sitter parse errors are reported as `syntax-error`.
