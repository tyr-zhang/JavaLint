# Authoring and Testing Custom Rules

Project-local rules live in rule files declared in `[lint] rule_files` of `.javalint/config.toml` (default: `.javalint/rules/builtin.toml` for built-in rule settings and `.javalint/rules/custom.toml` for `[[rule]]` definitions), or inline as `[[rule]]` inside the config / any `-c <file>` config. Run `javalint --init` if `.javalint/` does not exist, and `javalint rules` to check existing rule IDs. Adding a new rule file requires adding its path to `rule_files`; files are not auto-discovered.

## Common Rule Fields

Every `[[rule]]` entry supports:
- `id` (required, unique kebab-case)
- `kind` (`pattern`, `java`, `regex`, `ast`, `script`, or a template name)
- `severity` (`"warning"` default, or `"error"`)
- `message` (required)
- `fix` (optional remediation guidance shown in output)
- `paths` (optional include globs, e.g. `["src/main/**"]`)
- `exclude` (optional exclude globs, e.g. `["**/test/**", "**/*Test.java"]`)
- `min_java` / `max_java` (optional Java major version bounds, e.g. `min_java = 16`, `max_java = 8`)

## 1. Java Code Pattern Matching (`kind = "pattern"`, preferred)

Match Java snippets with metavariables (`$A`, `$B`) and variadic wildcards (`$...`). Repeated metavariables (e.g. `$X == $X`) enforce equality. `$VAR` interpolates in `message` and `fix`.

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

`where` predicates: `<VAR>_type`, `<VAR>_not_type`, `<VAR>_text`, `<VAR>_not_text`, `<VAR>_matches`, `<VAR>_not_matches`.

## 2. Declarative Java Rules (`kind = "java"`, preferred)

Express structural conventions using Java concepts without tree-sitter node names:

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

Supported `target` values: `class`, `interface`, `enum`, `record`, `method`, `constructor`, `field`, `call`, `new`, `annotation`, `import`, `catch`.

Supported filters (all AND): `name`/`names`, `name_pattern`/`not_name_pattern`, `modifiers`/`not_modifiers`, `has_annotation`/`not_annotation`, `type`/`types`, `receiver`/`receivers`, `in_annotation`/`not_in_annotation`, `in_class_pattern`/`not_in_class_pattern`, `import_pattern`, `max_lines`, `empty`.

## 3. Other Tiers

- **`kind = "regex"`**: Line regex via `pattern = '...'`.
- **Templates**: `typed-equality`, `forbidden-annotation`, `forbidden-call`, `forbidden-constructor`, `hardcoded-literal`, `line-length`, `node-length`, `naming`, `empty-block`.
- **`kind = "ast"`**: Tree-sitter S-expression `query` + `capture` + `where` predicates. Use `javalint ast <file.java>` to inspect node kinds.
- **`kind = "script"`**: Sandboxed Lua 5.4 (`script` or `script_path`) defining `function check(ctx)` with `ctx:all(kind)`, `ctx:type_of(node)`, `ctx:line(n)`, `ctx:report(node|line, msg)`, and lazy `node.kind`/`node.text`/`node.parent`/`node.children`/`node:field(name)`.

## 4. Testing Custom Rules (`javalint test`)

Add a `.test.java` file in the directory of a declared rule file (or pass its path to `javalint test`) with `// rule: <id>` and `// expect: <id>` comments:

```java
// rule: no-string-equality
class StringEqFixture {
    void f(String a, int x) {
        if (a == "x") {}   // expect: no-string-equality
        if (a == null) {}
        if (x == 1) {}
    }
}
```

Run `javalint test` and verify exit code `0` (positive lines fire, unannotated lines stay clean).
