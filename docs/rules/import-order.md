# import-order

Import statements must be sorted alphabetically by their full statement text
(`import` through `;`), case-sensitive. This gives one deterministic, easily
enforced convention.

## Bad

```java
import java.util.List;
import java.io.IOException;
```

## Good

```java
import java.io.IOException;
import java.util.List;
```
