# pojo-tostring-required

A class that declares fields should override `toString()` (Alibaba manual,
mandatory for POJOs). Without it, logs and error messages show only
`com.acme.Order@1f2a3b` — useless for diagnosis. A comment explaining why
toString is intentionally omitted does not suppress this rule; suppress
with `javalint-disable-next-line pojo-tostring-required` if truly needed.

Type-free approximation: any class with at least one field declaration and
no `toString` method is flagged; Lombok `@ToString` / `@Data` classes are
exempt (toString is generated).

## Bad

```java
public class Order {
    private String id;    // logs will show Order@1f2a3b
}
```

## Good

```java
public class Order {
    private String id;

    @Override
    public String toString() {
        return "Order{id='" + id + "'}";
    }
}
```
