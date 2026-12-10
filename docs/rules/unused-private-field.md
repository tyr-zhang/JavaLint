# unused-private-field

A `private` field that is never referenced anywhere carries dead state.
Remove it, or expose the data through behavior if it is genuinely needed.

Exemptions:
- Fields of classes annotated with Lombok `@Data`/`@Getter`/`@Setter`
  (generated accessors use them), and fields carrying those annotations
  directly.
- Written-only fields: at the syntax level javalint cannot distinguish
  reads from writes, so a field that is mentioned but never read is not
  flagged.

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
