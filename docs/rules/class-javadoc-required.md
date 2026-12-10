# class-javadoc-required

Every class, interface, enum, and annotation declaration must carry Javadoc
with an `@author` tag (Alibaba manual, mandatory). The author tag makes
ownership explicit for code review and archaeology.

## Bad

```java
public class OrderService {   // no javadoc
}
```

## Good

```java
/**
 * Order lifecycle handling for the checkout flow.
 * @author zhang.san
 */
public class OrderService {
}
```
