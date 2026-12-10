# equals-constant-first

Put the constant on the left of `equals` (Alibaba manual, mandatory).
`variable.equals("x")` throws NullPointerException when variable is null;
`"x".equals(variable)` returns false.

## Bad

```java
if (input.equals("Y")) { confirm(); }
```

## Good

```java
if ("Y".equals(input)) { confirm(); }
```
