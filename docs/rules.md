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
| `switch-fallthrough` | correctness | warning | — | Case without `break`/`return`/`throw` before the next case |
| `mutable-static-field` | correctness | warning | — | Non-final static collection field |
| `todo-comment` | style | warning | — | TODO/FIXME comments |

## Default best-practice pack (out of the box)

When a project has **no** `.javalint/config.toml`, javalint additionally loads
a shipped rule pack aimed at mistakes frequently made by generated Java code.
`javalint --init` materialises it as
`.javalint/rules/custom/best-practices.toml`, after which every rule can be
disabled or retuned by id. A project config replaces the embedded pack — it
is never silently added on top of an explicit configuration.

| Rule id | Severity | What it prevents |
| --- | --- | --- |
| `default-string-equality` | error | `String` compared with `==` / `!=` |
| `default-deprecated-boxed-constructor` | warning | `new String(...)`, `new Integer(...)`, other boxed constructors |
| `default-weak-random` | warning | `new Random()` in security-sensitive code |
| `default-generic-exception` | warning | `new Exception(...)` / `new RuntimeException(...)` |
| `default-thread-sleep` | warning | `Thread.sleep(...)` left in production code |
| `default-sql-concat` | warning | SQL assembled with `+` instead of bind parameters |
| `default-todo-comment` | warning | TODO/FIXME comments left behind |

The pack uses the `typed-equality`, `forbidden-constructor`, `forbidden-call`,
and `regex` tiers described below. To turn one off after `--init`:

```toml
# .javalint/config.toml
[lint]
disable = ["default-thread-sleep"]
```

### Boxed-number equality

The rule tracks locals, fields, and parameters declared with a wrapper type
in the same file, plus `Integer.valueOf(...)` and `new Integer(...)` shapes.
Comparing to `null` is exempt because that is the idiomatic null check.

```java
Integer count = getCount();
if (count == 1) { }        // flagged
if (count == null) { }     // not flagged
if (count.equals(1)) { }   // not flagged
```

This is a syntax-level approximation, not type inference. Use `options.types`
in `builtin.toml` to narrow which wrapper types are checked.

## Project-defined rules: `kind`

All project rules live in `.javalint/rules/custom/*.toml`. Every `[[rule]]`
has `id`, `message`, optional `severity` (default `warning`), and a `kind`.
Invalid kinds, missing parameters, or invalid queries are tool errors (exit 2).

### 1. `kind = "regex"` (default)

A Rust regex matched against each source line; one finding per matching line.

```toml
[[rule]]
id = "no-thread-sleep"
severity = "warning"
kind = "regex"
pattern = 'Thread\.sleep\s*\('
message = "Avoid Thread.sleep in production code."
```

Use TOML single quotes to avoid double-escaping backslashes. Regexes cannot
see declarations or AST structure; use the next tiers for those.

### 2. `kind = "ast"`

A tree-sitter-java query with named captures and optional predicates:

```toml
[[rule]]
id = "integer-eq-one"
kind = "ast"
query = '''
(binary_expression
  left: (identifier) @left
  "=="
  right: (decimal_integer_literal) @right) @hit
'''
where = { left_type = ["Integer", "Long"] }
# capture = "hit"          # optional; defaults to @hit, then the first capture
message = "Use equals() or unbox explicitly."
```

Predicates in `where`:

| Key | Meaning |
| --- | --- |
| `<capture>_type = ["Integer"]` | Captured identifier has that declared type in the same file (or is an `Integer.valueOf(...)` / `new Integer(...)` expression) |
| `<capture>_not_type = [...]` | The inverse |
| `<capture>_text = "=="` | Captured text equals the string |

All predicates must hold. Type information comes from a lightweight table of
locals, fields, parameters, and enhanced-for variables in the same file; it is
not full type resolution.

### 3. `kind = "script"`

A sandboxed Lua 5.4 script. Provide **exactly one** of inline `script` or
`script_path` (relative to the custom directory):

```toml
[[rule]]
id = "script-no-println"
kind = "script"
message = "Use a logger instead of println."
script_path = "scripts/no_println.lua"
```

```lua
-- scripts/no_println.lua
function check(ctx)
  for _, node in ipairs(ctx:all("method_invocation")) do
    if string.find(node.text, "println", 1, true) then
      ctx:report(node, nil)   -- nil uses the TOML message
    end
  end
end
```

Context API:

| Call | Result |
| --- | --- |
| `ctx:all(kind)` | Array of AST nodes of that node kind |
| `ctx:type_of(node)` | Declared type text or `nil` |
| `ctx:line(n)` | Source line `n` (1-based) |
| `ctx:report(node\|line, msg)` | Finding at the node or line; `msg` optional |
| `ctx.text`, `ctx.path` | Full source text and file path |

Node tables have `kind`, `text` (max 200 chars), `line`, `col`, `byte`, and
`children`. Only the `coroutine`, `table`, `string`, and `math` libraries are
available — no `io`, `os`, `package`, or `debug`. A 500,000-instruction budget,
a 4,000-node cap, and a depth cap of 8 keep scripts predictable. A script
error is printed to stderr and that rule is skipped for the file; it never
crashes the run.

### 4. Parameterised templates

Use a template name as `kind` for common checks without writing code:

| `kind` | Parameters | Meaning |
| --- | --- | --- |
| `typed-equality` | `types`, `operators` (default `==`,`!=`), `null_exempt` (default true) | Equality on typed values |
| `forbidden-annotation` | `names` (required) | Report listed annotation names |
| `forbidden-call` | `names` (required), `receivers` (optional) | Report method calls by name and optional receiver |
| `forbidden-constructor` | `names` (required) | Report `new Type(...)` by simple type name |
| `hardcoded-literal` | `name_pattern` (optional regex) | String literal assigned to a matching variable name |
| `line-length` | `max` (default 120) | Lines over the limit |
| `node-length` | `node` (required), `max` (default 50) | AST nodes spanning more than `max` lines |
| `naming` | `node` (required), `pattern` (required), `field` (default `name`) | Identifier not matching the regex |
| `empty-block` | `node` (required, e.g. `catch_clause`) | Node with an empty `{ ... }` block |

```toml
[[rule]]
id = "no-thread-sleep"
kind = "forbidden-call"
names = ["sleep"]
receivers = ["Thread"]
message = "Use a scheduler instead."
```

Custom rules are always active unless disabled. See
[configuration.md](configuration.md) for overrides and precedence.
