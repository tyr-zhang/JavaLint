# weak-encryption

`Cipher.getInstance` with `DES`, `3DES/DESede`, `RC4`, `Blowfish`, or any
`ECB` mode uses weak or structurally unsafe encryption. Prefer AES-GCM
with random nonces. Note: `Cipher.getInstance("AES")` alone defaults to
ECB mode and is flagged too. (SpotBugs: DES_USAGE, ECB_MODE.)

## Bad

```java
Cipher c = Cipher.getInstance("DES");
Cipher c2 = Cipher.getInstance("AES/ECB/PKCS5Padding");
```

## Good

```java
Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
```
