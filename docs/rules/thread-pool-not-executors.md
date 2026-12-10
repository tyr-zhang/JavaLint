# thread-pool-not-executors

Do not create thread pools via `Executors.newFixedThreadPool` /
`newSingleThreadExecutor` / `newCachedThreadPool` (Alibaba manual,
mandatory): their hidden unbounded queue or thread-count settings can
exhaust memory or threads. Construct `ThreadPoolExecutor` with explicit
core/maximum pool sizes, queue capacity, and rejection policy.

## Bad

```java
ExecutorService pool = Executors.newFixedThreadPool(10);
```

## Good

```java
ExecutorService pool = new ThreadPoolExecutor(
    10, 20, 60L, TimeUnit.SECONDS,
    new ArrayBlockingQueue<>(1000),
    new ThreadPoolExecutor.CallerRunsPolicy());
```
