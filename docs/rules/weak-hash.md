# weak-hash

`MessageDigest.getInstance` with `MD5`, `MD4`, `SHA`, or `SHA-1` selects a
broken hash function (collisions are practical). Use SHA-256/SHA-3 for
integrity and bcrypt/scrypt/Argon2 for passwords. (SpotBugs: WEAK_MESSAGE_DIGEST.)

## Bad

```java
MessageDigest md = MessageDigest.getInstance("MD5");
```

## Good

```java
MessageDigest md = MessageDigest.getInstance("SHA-256");
```
