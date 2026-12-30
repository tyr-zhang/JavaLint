# Rules

## Built-in rules

By default (`preset = "recommended"`), `javalint` only enables **runtime-correctness rules** — genuine bugs that cause crashes, silent data corruption, or wrong results (zero style/convention noise).

### Runtime correctness rules (`recommended` default; core subset in `minimal`)

| id | Default | Presets | Runtime bug prevented |
| --- | --- | --- | --- |
| `string-equality` | error | minimal, recommended | `String` compared with `==`/`!=` |
| `boxed-number-equality` | error | minimal, recommended | Boxed numbers (`Integer`/`Long`/etc.) compared with `==`/`!=` |
| `self-comparison` | error | minimal, recommended | `x == x`, `x.equals(x)`, `Objects.equals(x, x)`, `x = x` |
| `bigdecimal-double-constructor` | error | minimal, recommended | `new BigDecimal(double)` floating-point precision loss |
| `bigdecimal-equals` | error | recommended | `BigDecimal.equals()` compares scale (`1.0 != 1.00`) |
| `empty-catch` | error | minimal, recommended | Empty catch blocks silently swallowing exceptions |
| `return-in-finally` | error | minimal, recommended | `return`/`throw` inside `finally` discarding `try`/`catch` exceptions |
| `switch-fallthrough` | error | recommended | Missing `break`/`return`/`throw` falling into the next `case` |
| `collection-remove-in-foreach` | error | minimal, recommended | Mutating a collection inside its own `for-each` loop (`ConcurrentModificationException`) |
| `equals-without-hashcode` | error | recommended | Overriding `equals()` without `hashCode()` (or vice versa) |
| `inverted-null-check` | error | minimal, recommended | `x == null && x.foo()` or `x != null \|\| x.foo()` (`NullPointerException`) |
| `private-spring-aop` | error | minimal, recommended | `@Transactional`/`@Async`/`@Cacheable` on `private`/`static`/`final` methods |
| `mutable-static-field` | warning | recommended | Non-final static mutable collection shared across threads |
| `java-version-feature` | error | minimal, recommended | Java 9–17 syntax/APIs newer than target `java_version` |

### Opt-in style / convention / security rules (`all` preset or `lint.enable`)

| id | Category | Default | Options | Detects |
| --- | --- | --- | --- | --- |
| `hardcoded-credential` | security | error | — | String literal assigned to password/secret/token names |
| `switch-without-default` | convention | warning | — | Switch block without a `default` branch |
| `system-out-print` | convention | warning | — | `System.out.*` / `System.err.*` print calls |
| `transactional-annotation` | convention | warning | — | `@Transactional` usage for boundary review |
| `print-stack-trace` | convention | warning | — | `Throwable.printStackTrace()` calls |
| `line-too-long` | style | warning | `max` (default 120) | Lines over the limit |
| `todo-comment` | style | warning | — | TODO/FIXME comments |

## Project-defined rules

Project rules live in `javalint.toml` in the project root (as `[[rule]]` blocks),
in any directory configured via `lint.rules_dir` (`*.toml`), or in a standalone
`-c <file>` config. Every `[[rule]]` supports these common fields:

| Field | Required | Description |
| --- | --- | --- |
| `id` | yes | Unique kebab-case identifier |
| `kind` | no | Rule tier (`pattern`, `java`, `regex`, `ast`, `script`, or a template name; default `regex`) |
| `severity` | no | `"warning"` (default) or `"error"` |
| `message` | yes | Diagnostic message (`pattern` rules interpolate `$VAR`) |
| `fix` | no | Remediation hint shown in text, compact (`\| fix: ...`), and JSON output |
| `paths` | no | Glob list of files to include (default: all files) |
| `exclude` | no | Glob list of files to skip (e.g. `["**/test/**", "**/*Test.java"]`) |
| `min_java` / `max_java` | no | Optional Java major version bounds (e.g. `min_java = 16`, `max_java = 8`) |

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

Place `.test.java` fixtures in your `rules_dir` (or pass explicit paths to `javalint test`):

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
