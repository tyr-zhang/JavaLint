# braces-required

`if` / `else` / `for` / `while` / `do` bodies must always use braces, even
for a single statement (Alibaba manual, mandatory). Brace-less bodies are
the classic source of "the next line isn't part of the loop" bugs.

## Bad

```java
if (condition) execute();
for (int i = 0; i < n; i++) sum += i;
```

## Good

```java
if (condition) {
    execute();
}
for (int i = 0; i < n; i++) {
    sum += i;
}
```
