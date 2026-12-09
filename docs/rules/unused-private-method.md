# unused-private-method

A `private` method with no call sites is dead code (the compiler warning
only covers some cases). Remove it or, if it is part of an intended API,
make it package-private with a test.

## Bad

```java
class Report {
    private String format(Date d) { ... }   // nobody calls format
}
```

## Good

```java
class Report {
    // callers: render() uses it, or it is gone
}
```
