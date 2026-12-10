# hardcoded-credential

Passwords, secrets, tokens, and API keys must never be hardcoded in source
(mirrors SpotBugs HARD_CODE_PASSWORD and every secret-scanning tool).
Credentials in source end up in VCS history, build artifacts, and crash
dumps; load them from configuration or a secret manager.

Checked names (case-insensitive, underscores ignored): `password`, `passwd`,
`pwd`, `secret`, `token`, `apikey`, `accesskey`, `secretkey`, `credential`.

## Bad

```java
private static final String DB_PASSWORD = "hunter2";
String apiKey = "sk-live-1234567890";
```

## Good

```java
String apiKey = System.getenv("PAYMENT_API_KEY");
```
