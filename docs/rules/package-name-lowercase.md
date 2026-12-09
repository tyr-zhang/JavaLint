# package-name-lowercase

Every dot-separated segment of a package declaration must be lowercase
(`com.acme.orders`). Underscores and digits are allowed but discouraged
by convention.

## Bad

```java
package com.acme.Orders;
package com.Acme.orders;
```

## Good

```java
package com.acme.orders;
```
