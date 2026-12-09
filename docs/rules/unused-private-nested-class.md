# unused-private-nested-class

A `private` (or package-private) nested class that is never instantiated or
referenced is dead code.

## Bad

```java
class Parser {
    private static class Helper { ... }   // never referenced
}
```

## Good

Remove `Helper`, or use it.
