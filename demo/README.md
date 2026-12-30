# javalint Demo Projects

Three self-contained sample projects demonstrating how to use `javalint`:

| Demo | What it demonstrates | Command |
| --- | --- | --- |
| `01-quickstart/` | Out-of-the-box built-in rules + shipped best-practice pack (`javalint --init`) | `javalint --format compact demo/01-quickstart` |
| `02-custom-rules/` | Custom `pattern` & `java` rules, `exclude` globs for tests, `fix` interpolation, inline suppression, and `javalint test` | `javalint --format compact demo/02-custom-rules/src` <br> `javalint test demo/02-custom-rules/.javalint/rules/custom` |
| `03-compile-check/` | Two-phase `javac` compilation + AST lint (`compile.enabled = true`) | `javalint demo/03-compile-check` |
