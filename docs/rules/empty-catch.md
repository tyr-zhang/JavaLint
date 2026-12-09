# empty-catch

Catches an exception and silently ignores it. Empty (or comment-only) catch
blocks hide failures: the exception disappears without a trace, making bugs
hard to diagnose.

## Bad

```java
try {
    process(order);
} catch (IOException e) {
}
```

## Good

Handle the exception meaningfully, or rethrow / wrap it:

```java
try {
    process(order);
} catch (IOException e) {
    throw new UncheckedIOException("failed to process order", e);
}
```

If ignoring is genuinely correct, say so with a comment AND a suppression:

```java
// javalint-disable-next-line empty-catch best-effort cleanup, nothing to do
try {
    cleanup();
} catch (IOException e) {
}
```
