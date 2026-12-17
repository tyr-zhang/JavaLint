# Configuration

## Discovery

javalint walks up from the first target (or the current directory) looking
for `.javalint/config.toml`. The nearest one wins for the entire run; nested
configs do not cascade. If none is found, built-in defaults apply: javac
enabled, `recommended` strategy, `rules/` under `.javalint/`, plus the shipped
best-practice pack described below.

`javalint --init` writes `.javalint/config.toml`,
`.javalint/rules/builtin.toml`, `.javalint/rules/custom/README.md`, and — when
creating a new config — `.javalint/rules/custom/best-practices.toml`. It never
overwrites existing files.

## Default best-practice pack

When no `.javalint/config.toml` is discovered, javalint loads a built-in set of
seven project rules (ids prefixed `default-`) on top of the `recommended`
built-ins. They target generated-code mistakes such as `String` identity
comparison, deprecated boxed constructors, `Thread.sleep`, SQL concatenation,
and leftover TODOs; see [rules.md](rules.md) for the full list.

An explicit project config **replaces** this pack — it is never silently added
on top. `javalint --init` materialises the same rules under
`.javalint/rules/custom/`, so they remain active after init and can be tuned or
disabled by id:

```toml
[lint]
disable = ["default-thread-sleep"]

[rules."default-sql-concat"]
severity = "error"
```

## `config.toml`

```toml
[compile]
enabled = true                       # false: skip javac entirely
# release = "17"                     # passed to javac --release
encoding = "UTF-8"
classpath = ["lib/deps.jar", "build/classes"]
ignore_missing_dependencies = false

[lint]
preset = "recommended"               # minimal | recommended | all
rules_dir = "rules"                  # relative to .javalint/
enable = ["todo-comment"]            # add rules outside the preset
disable = ["line-too-long"]          # remove rules from any source
```

`classpath` entries are relative to the directory that contains `.javalint/`,
unless absolute. `release` absent means the installed JDK's default.

`ignore_missing_dependencies` only affects javac diagnostics whose message
starts with `cannot find symbol`, `cannot access`, or a missing `package`.
Syntax diagnostics keep `error` severity and the `syntax-error` rule id.

CLI flags override the config for a single run: `--no-compile` disables the
compile phase, `--strict` makes warnings fail the run, and `--format json`
selects machine-readable output.

## `rules/builtin.toml`

Settings for built-in **and** custom rule ids. Unknown ids are a tool error.

```toml
[rules."line-too-long"]
severity = "warning"                 # error | warning | off
options = { max = 100 }

[rules."boxed-number-equality"]
severity = "error"
options = { types = ["Integer", "Long"] }

[rules."todo-comment"]
enabled = true                       # force on even outside the preset
severity = "warning"

[rules."empty-catch"]
enabled = false                      # force off
```

Precedence, from strongest to weakest:

1. `lint.disable`, `enabled = false`, or `severity = "off"` — always off.
2. `lint.enable`, `enabled = true` — always on.
3. `lint.preset` membership — on by default.
4. Custom rules in `rules/custom/` — on by default unless disabled.

Severity defaults come from the rule; an entry's `severity` overrides it.
Options are rule-specific (see [rules.md](rules.md)).

## `rules/custom/*.toml`

Every `.toml` file in this directory is loaded, sorted by path. Each file can
define multiple rules. `kind` selects the analysis tier; it defaults to
`regex`:

```toml
# 1. line regex
[[rule]]
id = "no-todo-comments"
kind = "regex"
severity = "warning"
pattern = 'TODO|FIXME'
message = "Remove TODO comments before merging."

# 2. tree-sitter query with a same-file type predicate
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

# 3. sandboxed Lua script (inline or script_path)
[[rule]]
id = "script-no-println"
kind = "script"
script_path = "scripts/no_println.lua"   # relative to this directory
message = "Use a logger instead."

# 4. parameterised built-in analyser
[[rule]]
id = "no-thread-sleep"
kind = "forbidden-call"
names = ["sleep"]
receivers = ["Thread"]
message = "Use a scheduler instead."
```

Unknown kinds, missing parameters, invalid regexes/queries/scripts, duplicate
ids, and ids that collide with built-in rules are configuration errors (exit
`2`). Custom rules can be tuned or disabled in `builtin.toml` with a matching
`[rules."<id>"]` entry. `README.md` and non-`.toml` files in this directory —
including `.lua` scripts — are ignored by the loader unless referenced by
`script_path`. See [rules.md](rules.md) for every kind, predicate, script API
call, and template parameter.

## Example: the three requested checks

```java
@Transactional                       // transactional-annotation (warning)
public void place(Integer count) {
    System.out.println(count);       // system-out-print (warning)
    if (count == 1) { ... }          // boxed-number-equality (error)
}
```

To silence `system-out-print` for one project, add it to `lint.disable` or
set `[rules."system-out-print"] severity = "off"` in `builtin.toml`.
