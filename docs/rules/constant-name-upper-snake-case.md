# constant-name-upper-snake-case

Constants (`static final` fields, and all interface fields) must be
UPPER_SNAKE_CASE (`MAX_RETRIES`).

Two conventions are exempt by default, matching Checkstyle's default
`ConstantName` pattern: logger names (`log`, `logger`) and
`serialVersionUID`. Configure additional exemptions:

```toml
[rules.constant-name-upper-snake-case]
allow-names = ["log", "logger", "serialVersionUID", "UTF_8"]
```

## Bad

```java
static final int maxRetries = 3;
static final int MaxSize = 100;
```

## Good

```java
static final int MAX_RETRIES = 3;
private static final Logger logger = LoggerFactory.getLogger(Config.class);
```
