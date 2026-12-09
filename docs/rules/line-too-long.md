# line-too-long

Lines longer than the limit (default 120 characters) are flagged, one
finding per line. Configure with the `max` option:

```toml
[rules.line-too-long]
max = 100
```

## Bad

```java
String s = "a very long line that goes on and on and on and on and on and on and on and on ...";
```

## Good

Wrap long expressions across lines.
