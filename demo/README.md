# javalint Demo Projects

Five self-contained sample projects demonstrating how to use `javalint`:

| Demo | What it demonstrates | Command |
| --- | --- | --- |
| `01-quickstart/` | All 27 built-in rules enabled by default + explicit `rule_files` scaffold (`javalint --init`) | `javalint --format compact demo/01-quickstart` |
| `02-custom-rules/` | Custom `pattern` & `java` rules, `exclude` globs for tests, `fix` interpolation, inline suppression, and `javalint test` | `javalint --format compact demo/02-custom-rules/src` <br> `javalint test demo/02-custom-rules/.javalint/rules` |
| `03-compile-check/` | Two-phase `javac` compilation + AST lint (`compile.enabled = true`) | `javalint demo/03-compile-check` |
| `04-ceb-framework/` | CEB-Framework ruleset (API boundary `@InnerApi`/`@OuterApi`, `TxHelper` preference, `CebException`, `JsonHelper`, anti-HSG import guard) | `javalint --format compact demo/04-ceb-framework/src` <br> `javalint test demo/04-ceb-framework/.javalint/rules` |
| `05-hsg-framework/` | HSG-Framework ruleset (`@Entrance` on `@PostMapping`, `@Transactional` rollbackFor & no-Feign-in-tx, `@Async` visibility, `KontException`, anti-CEB import guard) | `javalint --format compact demo/05-hsg-framework/src` <br> `javalint test demo/05-hsg-framework/.javalint/rules` |
