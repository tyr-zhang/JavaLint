# Rules

## Built-in rules

Eleven built-in rules, grouped by purpose. Strategies select them in bulk:
`minimal` (the three original checks), `recommended` (everything except
TODO/FIXME), `all` (everything).

| id | Category | Default | Options | Detects |
| --- | --- | --- | --- | --- |
| `system-out-print` | convention | warning | — | `System.out.*` / `System.err.*` print calls |
| `transactional-annotation` | convention | warning | — | `@Transactional` (simple or qualified name) |
| `boxed-number-equality` | correctness | error | `types` (array, default all 8 wrappers) | `==` / `!=` on boxed numbers |
| `empty-catch` | correctness | error | — | Catch blocks with no statements |
| `print-stack-trace` | convention | warning | — | `Throwable.printStackTrace()` calls |
| `hardcoded-credential` | security | error | — | String literal assigned to password/secret/token names |
| `line-too-long` | style | warning | `max` (integer, default 120) | Lines over the limit |
| `switch-without-default` | correctness | warning | — | Switch block without a `default` branch |
| `switch-fallthrough` | correctness | warning | — | Case that may fall through (aware of `if/else`, blocks, `try/catch/finally`) |
| `mutable-static-field` | correctness | warning | — | Non-final static collection field |
| `todo-comment` | style | warning | — | TODO/FIXME comments |

## Default best-practice pack (out of the box)

When a project has **no** `.javalint/config.toml`, javalint additionally loads
a shipped rule pack aimed at mistakes frequently made in AI-generated Java code.
`javalint --init` materialises it as `.javalint/rules/custom/best-practices.toml`.

| Rule id | Severity | What it prevents |
| --- | --- | --- |
| `default-string-equality` | error | `String` compared with `==` / `!=` |
| `default-private-transactional` | error | `@Transactional` on `private` methods (ignored by Spring AOP) |
| `default-deprecated-boxed-constructor` | warning | `new String(...)`, `new Integer(...)`, other boxed constructors |
| `default-weak-random` | warning | `new Random()` in production code (tests excluded) |
| `default-generic-exception` | warning | `new Exception(...)` / `new RuntimeException(...)` (tests excluded) |
| `default-thread-sleep` | warning | `Thread.sleep(...)` in production code (tests excluded) |
| `default-sql-concat` | warning | SQL assembled with `+` instead of bind parameters |
| `default-todo-comment` | warning | TODO/FIXME comments left behind |

## Project-defined rules

All project rules live in `.javalint/rules/custom/*.toml`. Every `[[rule]]`
supports these common fields:

| Field | Required | Description |
| --- | --- | --- |
| `id` | yes | Unique kebab-case identifier |
| `kind` | no | Rule tier (`pattern`, `java`, `regex`, `ast`, `script`, or a template name; default `regex`) |
| `severity` | no | `"warning"` (default) or `"error"` |
| `message` | yes | Diagnostic message (`pattern` rules interpolate `$VAR`) |
| `fix` | no | Remediation hint shown in text, compact (`\| fix: ...`), and JSON output |
| `paths` | no | Glob list of files to include (default: all files) |
| `exclude` | no | Glob list of files to skip (e.g. `["**/test/**", "**/*Test.java"]`) |

Invalid kinds, globs, regexes, patterns, queries, or scripts are tool errors (exit `2`).

### 1. `kind = "pattern"` (recommended)

Semgrep-style Java code pattern matching. Write Java snippets directly with
metavariables (`$A`, `$B`) and variadic wildcards (`$...`). Repeated
metavariables (e.g. `$X == $X`) enforce textual equality.

```toml
[[rule]]
id = "no-string-equality"
kind = "pattern"
patterns = ["$A == $B", "$A != $B"]
where = { A_type = ["String"], B_not_text = "null" }
exclude = ["**/test/**", "**/*Test.java"]
severity = "error"
message = "Compare $A with equals(), not ==/!=."
fix = "Use Objects.equals($A, $B)."
```

Predicates in `where`:
- `<VAR>_type = ["String"]` / `<VAR>_not_type = [...]` (lexically scoped same-file type + literals/constructors/`valueOf`)
- `<VAR>_text = "..."` / `<VAR>_not_text = "null"`
- `<VAR>_matches = "regex"` / `<VAR>_not_matches = "regex"`

### 2. `kind = "java"` (recommended)

High-level declarative rules expressed in Java concepts — no tree-sitter node
names required:

```toml
[[rule]]
id = "no-http-in-tx"
kind = "java"
target = "call"
receiver = "RestTemplate"
in_annotation = ["Transactional"]
severity = "error"
message = "Do not perform HTTP calls inside a @Transactional method."
fix = "Move the RestTemplate call outside the transaction boundary."
```

- `target`: `class`, `interface`, `enum`, `record`, `method`, `constructor`, `field`, `call`, `new`, `annotation`, `import`, `catch`
- Filters (all AND): `name` / `names`, `name_pattern` / `not_name_pattern`, `modifiers` / `not_modifiers`, `has_annotation` / `not_annotation`, `type` / `types`, `receiver` / `receivers` (supports FQN, static imports, and variable types), `in_annotation` / `not_in_annotation`, `in_class_pattern` / `not_in_class_pattern`, `import_pattern`, `max_lines`, `empty`

### 3. `kind = "regex"`

A Rust regex matched per source line:

```toml
[[rule]]
id = "no-todo-comments"
kind = "regex"
pattern = 'TODO|FIXME'
message = "Remove TODO comments before merging."
```

### 4. Parameterised templates

| `kind` | Parameters | Meaning |
| --- | --- | --- |
| `typed-equality` | `types`, `operators` (default `==`,`!=`), `null_exempt` (default true) | Equality on lexically scoped typed values |
| `forbidden-annotation` | `names` (required) | Report listed annotation names |
| `forbidden-call` | `names` (required), `receivers` (optional) | Report method calls (supports FQN, static imports, receiver types) |
| `forbidden-constructor` | `names` (required) | Report `new Type(...)` by simple type name |
| `hardcoded-literal` | `name_pattern` (optional regex) | String literal assigned to a matching variable name |
| `line-length` | `max` (default 120) | Lines over the limit |
| `node-length` | `node` (required), `max` (default 50) | AST nodes spanning more than `max` lines |
| `naming` | `node` (required), `pattern` (required), `field` (default `name`) | Identifier not matching the regex |
| `empty-block` | `node` (required, e.g. `catch_clause`) | Node with an empty `{ ... }` block |

### 5. `kind = "ast"` (escape hatch)

Raw tree-sitter-java S-expression queries with `where` predicates (`<capture>_type`, `_not_type`, `_text`, `_not_text`, `_matches`, `_not_matches`). Run `javalint ast <file.java>` to inspect node kinds.

### 6. `kind = "script"` (escape hatch)

Sandboxed Lua 5.4 (`script` or `script_path`) defining `function check(ctx)`.
AST nodes are exposed lazily via `UserData` with **no depth cap, no node count
cap, and no text truncation**:

- Context: `ctx:all(kind)`, `ctx:type_of(node)` (lexically scoped), `ctx:line(n)`, `ctx:report(node|line, msg)`, `ctx.text`, `ctx.path`
- Node: `node.kind`, `node.text`, `node.line`, `node.col`, `node.byte`, `node.parent`, `node.children`, `node:field(name)`
- Only `coroutine`, `table`, `string`, and `math` stdlibs are loaded, bounded by a 500,000-instruction budget.

## Testing custom rules (`javalint test`)

Place `.test.java` fixtures under `.javalint/rules/custom/` (or pass explicit paths to `javalint test`):

```java
// rule: no-string-equality
class StringEqTest {
    void f(String a, int x) {
        if (a == "admin") {} // expect: no-string-equality
        if (a == null) {}
        if (x == 1) {}
    }
}
```

- `// rule: <id>` scopes assertions to that rule ID (ignoring unrelated rules).
- `// expect: <id>[, <id2>]` asserts that the line triggers those rules.
- Unannotated lines must not trigger the scoped rule(s).
