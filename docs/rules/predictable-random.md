# predictable-random

`new Random()` and `Math.random()` are predictable: with 48 bits of state
and time-derived seeds, their output is reproducible by an attacker. For
tokens, salts, and reset codes use `java.security.SecureRandom`. Using
them for non-security purposes (simulations, sampling) is fine — suppress
with a comment in that case.

## Bad

```java
String token = Long.toHexString(new Random().nextLong());
```

## Good

```java
String token = Long.toHexString(new SecureRandom().nextLong());
```
