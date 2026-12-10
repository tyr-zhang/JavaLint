# Vulnerability scanning coverage (PMD / FindBugs / Semgrep patterns)

javalint's `security` preset implements syntax-level vulnerability patterns
in the spirit of SpotBugs (FindBugs successor), PMD, and Semgrep. These are
the pattern-matching tier of vulnerability detection: deterministic, fast,
and low-noise, but **without dataflow or type resolution**.

Usage:

```bash
javalint --select security src/
```

## Covered patterns

| Rule | Pattern | Closest SpotBugs ID |
|---|---|---|
| `hardcoded-credential` | Credentials in string literals | HARD_CODE_PASSWORD |
| `weak-hash` | MD5/SHA-1 digests | WEAK_MESSAGE_DIGEST_MD5/SHA1 |
| `weak-encryption` | DES/RC4/Blowfish/ECB; bare AES (=ECB) | DES_USAGE, ECB_MODE_PROVIDER? |
| `predictable-random` | java.util.Random / Math.random for security | PREDICTABLE_RANDOM |
| `sql-injection-concat` | Concatenation in execute*/prepareStatement | SQL injection (taint-lite) |
| `insecure-deserialization` | ObjectInputStream.readObject | OBJECT_DESERIALIZATION |
| `xxe-unsafe-xml` | Parser without external-entity hardening | XXE (XML_DECODER) |

## Approximation notes (honest limits)

- `sql-injection-concat` is a **sink + concatenation** heuristic, not taint
  analysis: it cannot prove the concatenated part is user-controlled. True
  positives need dataflow; trusted-constant concatenations are suppressible.
- `xxe-unsafe-xml` checks whether the enclosing method mentions
  `setFeature`/`setProperty` — a hardening-done-elsewhere pattern (factory
  shared across classes) is missed.
- `predictable-random` flags all non-SecureRandom usage; benign uses
  (simulation, sampling) should be suppressed with a justification comment.
- Missing entirely (need dataflow/types): null-dereference bugs, resource
  leaks, concurrency hazards (double-checked locking, sync on non-final),
  numeric overflow, cross-site scripting sinks, SSRF, command injection.

For deep bug hunting pair javalint with SpotBugs (bytecode analysis) or
ErrorProne (compiler-integrated); javalint gives you the fast first pass
with no JVM required.
