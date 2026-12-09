# missing-override-annotation

Methods overriding `Object` methods (`equals`, `hashCode`, `toString`)
must be annotated `@Override`. The annotation turns accidental overloads
(wrong parameter type) into compile errors.

At the syntax level this rule checks these three known `Object` signatures;
other overridden methods cannot be identified without type resolution and
are exempt.

## Bad

```java
class Order {
    public boolean equals(Order other) { ... }   // overload, not override!
    public String tostring() { ... }
}
```

## Good

```java
class Order {
    @Override
    public boolean equals(Object other) { ... }
    @Override
    public String toString() { ... }
}
```
