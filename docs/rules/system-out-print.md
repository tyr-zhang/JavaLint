# system-out-print

`System.out.print*` and `System.err.print*` calls bypass logging
configuration, levels, and structured output. Use SLF4J/your logging
framework instead.

## Bad

```java
System.out.println("processed " + count);
System.err.println("failed");
```

## Good

```java
log.info("processed {}", count);
log.error("failed", ex);
```
