# Rules

## naming

| Rule | Severity | Description |
|---|---|---|
| [`class-name-pascal-case`](class-name-pascal-case.md) | warning | Class, interface, record, and enum names must be PascalCase. |
| [`method-name-camel-case`](method-name-camel-case.md) | warning | Method names must be lowerCamelCase. |
| [`constant-name-upper-snake-case`](constant-name-upper-snake-case.md) | warning | Constants must be UPPER_SNAKE_CASE. |
| [`variable-name-camel-case`](variable-name-camel-case.md) | warning | Local variable names must be lowerCamelCase. |
| [`package-name-lowercase`](package-name-lowercase.md) | warning | Package names must be all lowercase. |

## style

| Rule | Severity | Description |
|---|---|---|
| [`import-order`](import-order.md) | warning | Imports must be alphabetically ordered. |
| [`line-too-long`](line-too-long.md) | warning | Lines must not exceed the maximum width (default 120). |
| [`indentation-tabs`](indentation-tabs.md) | warning | Indentation must not use tab characters. |
| [`trailing-whitespace`](trailing-whitespace.md) | warning | Lines must not end with whitespace. |
| [`missing-newline-at-eof`](missing-newline-at-eof.md) | warning | Files must end with a newline. |

## design

| Rule | Severity | Description |
|---|---|---|
| [`cyclomatic-complexity`](cyclomatic-complexity.md) | warning | Method cyclomatic complexity must not exceed the threshold (default 10). |
| [`method-too-long`](method-too-long.md) | warning | Method bodies must not exceed the maximum line count (default 100). |
| [`class-too-long`](class-too-long.md) | warning | Type declarations must not exceed the maximum line count (default 200). |
| [`too-many-parameters`](too-many-parameters.md) | warning | Methods and constructors must not exceed the maximum parameter count (default 7). |
| [`deep-nesting`](deep-nesting.md) | warning | Control-flow nesting must not exceed the maximum depth (default 4). |

## errorprone

| Rule | Severity | Description |
|---|---|---|
| [`empty-catch`](empty-catch.md) | error | Catch blocks must not be empty. |
| [`equals-without-hashcode`](equals-without-hashcode.md) | error | Overriding equals requires overriding hashCode. |
| [`switch-without-default`](switch-without-default.md) | warning | Switch statements must include a default branch. |
| [`system-out-print`](system-out-print.md) | warning | Use a logger instead of System.out/err. |
| [`missing-override-annotation`](missing-override-annotation.md) | warning | equals/hashCode/toString implementations must be annotated @Override. |

## unused

| Rule | Severity | Description |
|---|---|---|
| [`unused-import`](unused-import.md) | warning | Imports that are never referenced must be removed. |
| [`unused-local-variable`](unused-local-variable.md) | warning | Local variables that are never read must be removed. |
| [`unused-private-field`](unused-private-field.md) | warning | Private fields that are never referenced must be removed. |
| [`unused-private-method`](unused-private-method.md) | warning | Private methods with no call sites must be removed. |
| [`unused-private-nested-class`](unused-private-nested-class.md) | warning | Unused private nested classes must be removed. |

