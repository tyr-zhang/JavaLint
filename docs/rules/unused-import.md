# unused-import

Imports whose type or member is never referenced in the file are dead code
and obscure where types come from. Wildcard imports (`.*`) are exempt from
this check.

## Bad

```java
import java.util.ArrayList;   // never used
import java.util.List;

public class A {
    List<String> xs;
}
```

## Good

```java
import java.util.List;

public class A {
    List<String> xs;
}
```
