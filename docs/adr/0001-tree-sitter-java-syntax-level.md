# tree-sitter-java frontend, syntax-level analysis

JavaLint needs a Java parser written in Rust. We adopt **tree-sitter-java** and scope v1 analysis to the **syntax level** (CST only — no type resolution, no symbol table, no cross-file analysis). tree-sitter-java is the only mature, production-proven Java parser usable from Rust (tree-sitter-org owned, ~16M crates.io downloads, GitHub code navigation); its grammar covers all Java 8–21 syntax (records, sealed, switch patterns, text blocks, unnamed variables, module-info). Type-aware rules would require rebuilding part of the Java type system in Rust — an order-of-magnitude complexity jump that the JVM-based tools solve by living on the JVM; we accept being syntax-only instead.

**Considered options**: hand-written Rust parsers (`java-lang`, `cure-java-parser`, `feijoada`) — all under a year old with negligible adoption; a type-aware frontend — rejected for scope, revisit only if a viable semantic layer appears.

**Consequences**: the grammar's known gaps become ours — `case null, default` reports as `syntax-error`, `var` is identified by text rather than a dedicated node. Upstream maintenance is quiet (feature-complete since 2024-12); if it stalls, forking is cheap (MIT, small grammar), and the frontend is isolated in its own crate to keep that swap contained.
