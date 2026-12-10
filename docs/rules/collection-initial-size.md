# collection-initial-size

Initialize collections with their expected size (Alibaba manual,
recommended). `new HashMap<>()` grows by repeated rehashing; a sized
constructor avoids it.

## Bad

```java
Map<String, Order> byId = new HashMap<>();
```

## Good

```java
Map<String, Order> byId = new HashMap<>(expectedCount * 4 / 3 + 1);
```
