# Rules

## Built-in rules

All **27 built-in rules** are enabled by default — there are no presets or strategies. Disable or retune any of them via `[rules."<id>"]` in a declared rule file (`.javalint/rules/builtin.toml` by default) or inline in the config file. See [configuration.md](configuration.md) for details.

| id | Default | Category | What it catches |
| --- | --- | --- | --- |
| `string-equality` | error | correctness | `String` compared with `==`/`!=` |
| `boxed-number-equality` | error | correctness | Boxed numbers (`Integer`/`Long`/etc.) compared with `==`/`!=` |
| `self-comparison` | error | correctness | `x == x`, `x.equals(x)`, `Objects.equals(x, x)`, `x = x` |
| `bigdecimal-double-constructor` | error | correctness | `new BigDecimal(double)` floating-point precision loss |
| `bigdecimal-equals` | error | correctness | `BigDecimal.equals()` compares scale (`1.0 != 1.00`) |
| `bigdecimal-ignored-result` | error | correctness | Discarded result of an immutable `BigDecimal` operation (e.g. `a.add(b);`) |
| `bigdecimal-divide-without-rounding` | error | correctness | Exact `BigDecimal.divide()` on constants with a proven non-terminating quotient |
| `division-by-zero` | error | correctness | Statically proven zero divisor in integer `/`, `%`, or `BigDecimal.divide()` |
| `integer-overflow` | error | correctness | Statically proven `int`/`long` arithmetic overflow via local constant propagation |
| `empty-catch` | error | correctness | Empty catch blocks silently swallowing exceptions |
| `return-in-finally` | error | correctness | `return`/`throw` inside `finally` discarding `try`/`catch` exceptions |
| `exception-lost` | error | correctness | `throw new ...Exception(...)` inside `catch` without passing the caught cause |
| `switch-fallthrough` | error | correctness | Missing `break`/`return`/`throw` falling into the next `case` |
| `collection-remove-in-foreach` | error | correctness | Mutating a collection inside its own `for-each` loop (`ConcurrentModificationException`) |
| `equals-without-hashcode` | error | correctness | Overriding `equals()` without `hashCode()` (or vice versa) |
| `inverted-null-check` | error | correctness | `x == null && x.foo()` or `x != null \|\| x.foo()` (`NullPointerException`) |
| `nullable-unboxing` | error | correctness | Unboxing a wrapper proven `null` or annotated `@Nullable` (`NullPointerException`) |
| `private-spring-aop` | error | correctness | `@Transactional`/`@Async`/`@Cacheable` on `private`/`static`/`final` methods |
| `mutable-static-field` | warning | correctness | Non-final static mutable collection shared across threads |
| `java-version-feature` | error | compatibility | Java 9–17 syntax/APIs newer than target `java_version` |
| `hardcoded-credential` | error | security | String literal assigned to password/secret/token names |
| `switch-without-default` | warning | convention | Switch block without a `default` branch |
| `system-out-print` | warning | convention | `System.out.*` / `System.err.*` print calls |
| `transactional-annotation` | warning | convention | `@Transactional` usage for boundary review |
| `print-stack-trace` | warning | convention | `Throwable.printStackTrace()` calls |
| `line-too-long` | warning | style | Lines over the limit (`max`, default 120) |
| `todo-comment` | warning | style | TODO/FIXME comments |

## Project-defined rules

Project rules live in rule files declared in `[lint] rule_files` of `.javalint/config.toml` (default: `rules/builtin.toml` and `rules/custom.toml`), or inline as `[[rule]]` in the config file / any `-c <file>` config. Declared files may contain both `[rules.*]` overrides for built-ins and `[[rule]]` custom rules. Adding a new rule file requires adding its path to `rule_files` — files are not auto-discovered. Every `[[rule]]` supports these common fields:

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

Place `.test.java` fixtures in the directories of your declared `rule_files` (or pass explicit paths to `javalint test`):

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
