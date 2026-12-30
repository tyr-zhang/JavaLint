# Custom rules

Drop `.toml` files here, one or more `[[rule]]` entries each. Every rule
supports optional `fix` (remediation hint for AI agents/developers), `paths`
(include globs), and `exclude` (exclude globs, e.g. `["**/test/**"]`).

Test your rules anytime with:

```bash
javalint test
```

## 1. Java code pattern matching (`kind = "pattern"`, recommended)

Write Java code snippets directly with metavariables (`$A`, `$B`) and variadic
wildcards (`$...`). No tree-sitter syntax needed.

```toml
[[rule]]
id = "no-string-eq"
kind = "pattern"
patterns = ["$A == $B", "$A != $B"]
where = { A_type = ["String"], B_not_text = "null" }
severity = "error"
message = "Do not compare String $A with ==."
fix = "Use Objects.equals($A, $B)."
```

`where` predicates: `<VAR>_type`, `<VAR>_not_type`, `<VAR>_text`,
`<VAR>_not_text`, `<VAR>_matches`, `<VAR>_not_matches`.

## 2. Declarative Java rules (`kind = "java"`, recommended)

Express conventions using Java concepts (`target = "class" | "interface" |
"enum" | "record" | "method" | "constructor" | "field" | "call" | "new" |
"annotation" | "import" | "catch"`):

```toml
[[rule]]
id = "no-private-transactional"
kind = "java"
target = "method"
has_annotation = ["Transactional"]
modifiers = ["private"]
severity = "error"
message = "@Transactional on private methods is ignored by Spring AOP."
fix = "Make the method public or move it to another Spring bean."
```

## 3. Regex (`kind = "regex"`)

```toml
[[rule]]
id = "no-todo-comments"
kind = "regex"
pattern = 'TODO|FIXME'
message = "Remove TODO comments before merging."
```

## 4. Parameterised templates, AST queries, and Lua scripts

Templates (`typed-equality`, `forbidden-annotation`, `forbidden-call`,
`forbidden-constructor`, `hardcoded-literal`, `line-length`, `node-length`,
`naming`, `empty-block`), raw tree-sitter queries (`kind = "ast"`), and
sandboxed Lua 5.4 (`kind = "script"`) are also supported. Run
`javalint ast path/to/File.java` to inspect the AST when authoring advanced rules.
