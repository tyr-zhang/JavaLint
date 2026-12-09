# missing-newline-at-eof

Source files must end with exactly a newline (`\n`). POSIX tools, diffs, and
concatenation all behave better with a final newline.

## Bad

```java
public class A {}   // no trailing newline
```

## Good

```java
public class A {}
```
