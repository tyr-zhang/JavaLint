# equals-without-hashcode

A class that overrides `equals(Object)` must also override `hashCode()`.
Equal objects must have equal hash codes, or the class misbehaves in
`HashMap`, `HashSet`, and `Hashtable`.

## Bad

```java
class Point {
    private final int x;
    @Override
    public boolean equals(Object o) { return o instanceof Point p && p.x == x; }
    // no hashCode!
}
```

## Good

Override both (or use a record, which generates both).
