# variable-name-camel-case

Local variables (including `for`-each variables) must be lowerCamelCase
(`orderCount`).

## Bad

```java
int OrderCount = 0;
for (String name : names) {}
```

## Good

```java
int orderCount = 0;
for (String item : items) {}
```
