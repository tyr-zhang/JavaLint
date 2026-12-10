# no-print-stack-trace

Do not call `e.printStackTrace()`. The stack trace goes to stderr,
bypassing log levels, formats, and collection. Use the logging framework
with the exception as the last argument.

## Bad

```java
} catch (IOException e) {
    e.printStackTrace();
}
```

## Good

```java
} catch (IOException e) {
    log.error("failed to process order", e);
}
```
