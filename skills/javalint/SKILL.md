---
name: javalint
description: Fast Java linting with `javalint`. Use to check and fix Java code quickly, or consult references for installation, configuration, and authoring custom rules.
---

# javalint

Run fast, low-token Java lint checks on changed files or directories:

```bash
javalint --format compact <paths>
```

1. Fix `error` findings first, following the `| fix:` hint when present.
2. Re-run `javalint --format compact <paths>` until clean (exit code `0`).

## References

Read only when needed:
- Installation, CLI flags, config, and inline suppressions: [references/install-and-cli.md](references/install-and-cli.md)
- Authoring and testing custom Java rules: [references/custom-rules.md](references/custom-rules.md)
