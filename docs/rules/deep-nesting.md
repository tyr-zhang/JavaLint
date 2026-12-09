# deep-nesting

The deepest chain of nested control structures (`if`, loops, `try`,
`switch`) inside a method must stay at or below the limit (default 4).
Deeper nesting is hard to follow; extract methods or invert conditions.

```toml
[rules.deep-nesting]
max = 3
```
