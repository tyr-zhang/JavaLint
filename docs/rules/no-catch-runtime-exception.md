# no-catch-runtime-exception

Do not catch `RuntimeException` and its library-defined subclasses
(`NullPointerException`, `IndexOutOfBoundsException`, `ClassCastException`,
`ArrayIndexOutOfBoundsException`, `ArrayStoreException`,
`ArithmeticException`, `IllegalStateException`, `IllegalArgumentException`).
These indicate programming errors; the fix is to prevent them with null
checks and bounds checks, not to swallow them.

## Bad

```java
try {
    order.pay();
} catch (NullPointerException e) {   // hides a real bug
    log.warn("ignored");
}
```

## Good

```java
if (order != null) {
    order.pay();
}
```
