# long-suffix-uppercase

Integer literals of type `long` must use an uppercase `L` suffix
(Alibaba manual, mandatory). Lowercase `l` is visually indistinguishable
from `1` in many fonts: `2l` reads as `21`.

## Bad

```java
long id = 2l;
```

## Good

```java
long id = 2L;
```
