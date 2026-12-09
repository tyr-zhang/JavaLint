# indentation-tabs

Leading whitespace must not contain tab characters. Mixed tab/space
indentation renders differently across tools; javalint standardizes on
spaces.

## Bad

```java
class A {
→void m() {}   // leading tab
}
```

## Good

```java
class A {
    void m() {}   // four spaces
}
```
