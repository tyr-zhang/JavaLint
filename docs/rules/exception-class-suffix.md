# exception-class-suffix

Custom exception class names must end with `Exception` (Alibaba manual,
mandatory): `catch (OrderNotFound e)` reads wrong; `OrderNotFoundException`
states what it is.

## Bad

```java
public class OrderNotFound extends RuntimeException { }
```

## Good

```java
public class OrderNotFoundException extends RuntimeException { }
```
