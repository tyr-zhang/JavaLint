# string-concat-in-loop

Do not concatenate strings with `+` inside loops (Alibaba manual,
recommended); every `+` allocates a new String. Use StringBuilder.append.

javalint flags `+` expressions whose operand is a string literal — the
syntactically certain case of concatenation (type-free approximation).

## Bad

```java
String page = "";
for (Order o : orders) {
    page = page + o.render();   // O(n^2) allocations
}
```

## Good

```java
StringBuilder sb = new StringBuilder();
for (Order o : orders) {
    sb.append(o.render());
}
```
