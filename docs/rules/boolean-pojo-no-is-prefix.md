# boolean-pojo-no-is-prefix

POJO boolean attributes must not start with `is` (Alibaba manual,
mandatory). `isSuccess` produces getter `isSuccess()`, which some RPC
frameworks deserialize as property `success` — dropping the flag entirely.

## Bad

```java
private boolean isSuccess;
```

## Good

```java
private boolean success;
```
