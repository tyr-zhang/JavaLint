# throw-generic-exception

Do not throw `Exception`, `RuntimeException`, or `Throwable` directly
(Alibaba manual, mandatory). Callers cannot catch them meaningfully; define
a business exception with context instead.

## Bad

```java
if (order == null) {
    throw new RuntimeException("order not found");
}
```

## Good

```java
if (order == null) {
    throw new OrderNotFoundException(orderId);
}
```
