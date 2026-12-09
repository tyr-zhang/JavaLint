# trailing-whitespace

No line may end with spaces or tabs before the newline. Trailing whitespace
creates diff noise and is invisible in review.

## Bad

```java
int x = 1;␠␠
```

## Good

```java
int x = 1;
```
