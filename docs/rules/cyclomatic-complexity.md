# cyclomatic-complexity

A method whose cyclomatic complexity exceeds the threshold (default 10) has
too many independent paths; decompose it. Counted decision points: `if`,
`for`, `while`, `do`, each `case`, `catch`, `&&`, `||`, ternary `?:`, and
`when` guards.

```toml
[rules.cyclomatic-complexity]
max = 8
```
