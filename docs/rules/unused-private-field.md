# unused-private-field

A `private` field that is never referenced anywhere carries dead state.
Remove it, or expose the data through behavior if it is genuinely needed.

Note: at the syntax level javalint cannot distinguish reads from writes, so
a field that is only ever written (but mentioned) is not flagged.

## Bad

```java
class Cache {
    private int legacySize;      // never mentioned anywhere
    int capacity() { return 16; }
}
```

## Good

```java
class Cache {
    private int capacity;        // read by capacity()
    int capacity() { return capacity; }
}
```
