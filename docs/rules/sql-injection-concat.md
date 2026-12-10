# sql-injection-concat

`execute*` / `prepareStatement` calls whose argument is concatenated with
`+` build SQL from fragments — the classic injection sink. Use
PreparedStatement with `?` placeholders and bound parameters.

Type-free approximation: javalint flags concatenation inside these calls;
a concatenation of two trusted constants is a false positive — suppress
with a justification comment in that case.

## Bad

```java
stmt.executeQuery("SELECT * FROM users WHERE id = " + userId);
```

## Good

```java
PreparedStatement ps = conn.prepareStatement(
    "SELECT * FROM users WHERE id = ?");
ps.setLong(1, userId);
```
