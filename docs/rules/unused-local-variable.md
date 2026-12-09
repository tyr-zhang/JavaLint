# unused-local-variable

A local variable whose value is never read after assignment is dead code:
the computation is wasted and the reader wonders why it exists.

## Bad

```java
int total = compute();   // never read afterwards
return done;
```

## Good

Remove the variable, or return/use the computed value.
