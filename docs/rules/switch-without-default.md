# switch-without-default

Every `switch` must handle the default case, either explicitly or via a
sealed pattern-match that the compiler proves exhaustive. A missing default
silently ignores unexpected values.

## Bad

```java
switch (status) {
    case ACTIVE -> start();
    case IDLE -> stop();
    // what if status is PAUSED?
}
```

## Good

```java
switch (status) {
    case ACTIVE -> start();
    case IDLE -> stop();
    default -> log.warn("unexpected status: " + status);
}
```
