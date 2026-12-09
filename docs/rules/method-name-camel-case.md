# method-name-camel-case

Method names must be lowerCamelCase (`loadOrder`). Constructors are separate
declarations and are exempt.

## Bad

```java
class Repo {
    Order Load_Order() { return null; }
}
```

## Good

```java
class Repo {
    Order loadOrder() { return null; }
}
```
