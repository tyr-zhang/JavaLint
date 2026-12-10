# abstract-class-prefix

Abstract class names must start with `Abstract` or `Base` (Alibaba manual,
mandatory). The prefix tells readers the class is not directly
instantiable.

## Bad

```java
public abstract class OrderProcessor { }
```

## Good

```java
public abstract class AbstractOrderProcessor { }
```
