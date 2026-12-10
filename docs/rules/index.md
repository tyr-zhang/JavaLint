# Rules

## naming

| Rule | Severity | Description |
|---|---|---|
| [`class-name-pascal-case`](class-name-pascal-case.md) | warning | Class, interface, record, and enum names must be PascalCase. |
| [`method-name-camel-case`](method-name-camel-case.md) | warning | Method names must be lowerCamelCase. |
| [`constant-name-upper-snake-case`](constant-name-upper-snake-case.md) | warning | Constants must be UPPER_SNAKE_CASE. |
| [`variable-name-camel-case`](variable-name-camel-case.md) | warning | Local variable names must be lowerCamelCase. |
| [`package-name-lowercase`](package-name-lowercase.md) | warning | Package names must be all lowercase. |
| [`boolean-pojo-no-is-prefix`](boolean-pojo-no-is-prefix.md) | error | Boolean POJO fields must not use the is prefix (Alibaba: mandatory). |
| [`abstract-class-prefix`](abstract-class-prefix.md) | error | Abstract classes must start with Abstract or Base (Alibaba: mandatory). |
| [`exception-class-suffix`](exception-class-suffix.md) | error | Exception classes must end with Exception (Alibaba: mandatory). |

## style

| Rule | Severity | Description |
|---|---|---|
| [`import-order`](import-order.md) | warning | Imports must be alphabetically ordered. |
| [`line-too-long`](line-too-long.md) | warning | Lines must not exceed the maximum width (default 120). |
| [`indentation-tabs`](indentation-tabs.md) | warning | Indentation must not use tab characters. |
| [`trailing-whitespace`](trailing-whitespace.md) | warning | Lines must not end with whitespace. |
| [`missing-newline-at-eof`](missing-newline-at-eof.md) | warning | Files must end with a newline. |
| [`braces-required`](braces-required.md) | error | if/else/for/while/do bodies must use braces (Alibaba: mandatory). |
| [`class-javadoc-required`](class-javadoc-required.md) | error | Classes need Javadoc with @author (Alibaba: mandatory). |
| [`comment-space`](comment-space.md) | error | Line comments need exactly one space after // (Alibaba: mandatory). |
| [`long-suffix-uppercase`](long-suffix-uppercase.md) | error | long literals must use an uppercase L suffix (Alibaba: mandatory). |

## design

| Rule | Severity | Description |
|---|---|---|
| [`cyclomatic-complexity`](cyclomatic-complexity.md) | warning | Method cyclomatic complexity must not exceed the threshold (default 10). |
| [`method-too-long`](method-too-long.md) | warning | Method bodies must not exceed the maximum line count (default 100). |
| [`class-too-long`](class-too-long.md) | warning | Type declarations must not exceed the maximum line count (default 200). |
| [`too-many-parameters`](too-many-parameters.md) | warning | Methods and constructors must not exceed the maximum parameter count (default 7). |
| [`deep-nesting`](deep-nesting.md) | warning | Control-flow nesting must not exceed the maximum depth (default 4). |
| [`string-concat-in-loop`](string-concat-in-loop.md) | warning | Use StringBuilder instead of string concatenation in loops (Alibaba: recommended). |
| [`collection-initial-size`](collection-initial-size.md) | warning | Initialize collections with an expected size (Alibaba: recommended). |

## errorprone

| Rule | Severity | Description |
|---|---|---|
| [`empty-catch`](empty-catch.md) | error | Catch blocks must not be empty. |
| [`equals-without-hashcode`](equals-without-hashcode.md) | error | Overriding equals requires overriding hashCode. |
| [`switch-without-default`](switch-without-default.md) | warning | Switch statements must include a default branch. |
| [`system-out-print`](system-out-print.md) | warning | Use a logger instead of System.out/err. |
| [`missing-override-annotation`](missing-override-annotation.md) | warning | equals/hashCode/toString implementations must be annotated @Override. |
| [`no-catch-runtime-exception`](no-catch-runtime-exception.md) | error | Never catch RuntimeException or its library subclasses (Alibaba: mandatory). |
| [`throw-generic-exception`](throw-generic-exception.md) | error | Never throw raw Exception/RuntimeException/Throwable (Alibaba: mandatory). |
| [`no-print-stack-trace`](no-print-stack-trace.md) | error | Use logging instead of e.printStackTrace() (Alibaba: mandatory). |
| [`thread-pool-not-executors`](thread-pool-not-executors.md) | error | Create ThreadPoolExecutor directly, not via Executors (Alibaba: mandatory). |
| [`thread-create-directly`](thread-create-directly.md) | error | Threads must come from a pool, not new Thread (Alibaba: mandatory). |
| [`foreach-no-add-remove`](foreach-no-add-remove.md) | error | foreach must not add/remove elements of the iterated collection (Alibaba: mandatory). |
| [`equals-constant-first`](equals-constant-first.md) | error | Put constants on the left of equals to avoid NPE (Alibaba: mandatory). |
| [`pojo-tostring-required`](pojo-tostring-required.md) | warning | Classes with fields should override toString (Alibaba: mandatory for POJOs). |

## unused

| Rule | Severity | Description |
|---|---|---|
| [`unused-import`](unused-import.md) | warning | Imports that are never referenced must be removed. |
| [`unused-local-variable`](unused-local-variable.md) | warning | Local variables that are never read must be removed. |
| [`unused-private-field`](unused-private-field.md) | warning | Private fields that are never referenced must be removed. |
| [`unused-private-method`](unused-private-method.md) | warning | Private methods with no call sites must be removed. |
| [`unused-private-nested-class`](unused-private-nested-class.md) | warning | Unused private nested classes must be removed. |

## security

| Rule | Severity | Description |
|---|---|---|
| [`hardcoded-credential`](hardcoded-credential.md) | error | Credentials must not be hardcoded as string literals. |
| [`weak-hash`](weak-hash.md) | error | MD5/SHA-1 hashes are broken; use SHA-256 or stronger. |
| [`weak-encryption`](weak-encryption.md) | error | DES/RC4/Blowfish/ECB are weak; use AES-GCM. |
| [`predictable-random`](predictable-random.md) | warning | java.util.Random is predictable; use SecureRandom for security values. |
| [`sql-injection-concat`](sql-injection-concat.md) | error | SQL built by concatenation is injectable; use PreparedStatement. |
| [`insecure-deserialization`](insecure-deserialization.md) | error | ObjectInputStream.readObject on untrusted input is an RCE vector. |
| [`xxe-unsafe-xml`](xxe-unsafe-xml.md) | warning | XML parsers must disable external entities (XXE). |

