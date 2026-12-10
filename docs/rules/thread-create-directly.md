# thread-create-directly

Do not create threads with `new Thread(...)` (Alibaba manual, mandatory):
direct creation has no reuse, no bound, and no naming for diagnosis. Use a
ThreadPoolExecutor and pass a meaningful thread name via a ThreadFactory.

## Bad

```java
new Thread(() -> process(order)).start();
```

## Good

```java
executor.execute(() -> process(order));
```
