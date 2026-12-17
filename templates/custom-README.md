# Custom rules

Drop `.toml` files here, one or more `[[rule]]` entries each. `kind` selects
the analysis tier; it defaults to `regex`.

If you ran `javalint --init`, `best-practices.toml` here is the shipped default
pack. Keep it to retain out-of-the-box checks, or edit/disable individual rules
by id in `builtin.toml` or `config.toml`.

## 1. Regex (line patterns)

```toml
[[rule]]
id = "no-todo-comments"
kind = "regex"
severity = "warning"
pattern = 'TODO|FIXME'
message = "Remove TODO comments before merging."
```

## 2. AST query with a type predicate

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
where = { left_type = ["Integer"] }
message = "Use equals() or unbox explicitly."
```

Predicates: `<capture>_type`, `<capture>_not_type`, `<capture>_text`.
Types come from a same-file declaration table (locals, fields, parameters).

## 3. Sandboxed Lua script

```toml
[[rule]]
id = "script-no-println"
kind = "script"
script_path = "scripts/no_println.lua"
message = "Use a logger instead."
```

```lua
-- scripts/no_println.lua
function check(ctx)
  for _, node in ipairs(ctx:all("method_invocation")) do
    if string.find(node.text, "println", 1, true) then
      ctx:report(node, nil)
    end
  end
end
```

`ctx` also offers `type_of(node)`, `line(n)`, `text`, `path`, and
`report(line, msg)`. Only the `coroutine`, `table`, `string`, and `math`
libraries are available; an instruction budget bounds execution. Script
errors are printed to stderr and skipped, never fatal.

## 4. Parameterised templates

```toml
[[rule]]
id = "no-thread-sleep"
kind = "forbidden-call"
names = ["sleep"]
receivers = ["Thread"]
message = "Use a scheduler instead."
```

Templates: `typed-equality`, `forbidden-annotation`, `forbidden-call`,
`hardcoded-literal`, `line-length`, `node-length`, `naming`, `empty-block`.

## Tuning

Every custom rule can be retuned or disabled by id in `builtin.toml`:

```toml
[rules."no-thread-sleep"]
severity = "error"
```

Full details: [docs/rules.md](../../docs/rules.md).
