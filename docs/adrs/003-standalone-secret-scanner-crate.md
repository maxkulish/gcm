# ADR-003: The secret scanner is a standalone crate

**Status:** Accepted
**Date:** 2026-12-26
**Design Doc:** [2026-12-26-secret-scanner-crate.md](../designs/2026-12-26-secret-scanner-crate.md)
**Amends:** [ADR-002](002-library-boundary.md), Decisions 1 and 7 and the Library Surface section, for the secret scanner only

## Context

ADR-002 kept the scanner in the library target of gcm and named independent versioning as the reason to split later. That reason now exists: projects that have nothing to do with commits need the scanner, and they scan text that they do not trust. As part of gcm, the scanner brings `config`, `provider` and `status` with it, needs a gcm release for each fix, and obeys `gcm:allow` and diff headers in the scanned text.

## Decision

1. The engine, the rules and their tests live in [`leakmask`](https://github.com/maxkulish/leakmask), a public repository with its own versions, under Apache-2.0.
2. gcm depends on it through Git, pinned by commit. Neither crate is on crates.io.
3. The policy of gcm stays in gcm: scan modes and their default, `GCM_SECRET_SCAN`, the allow pragma, diff metadata lines and ignored paths. `src/privacy/policy.rs` applies it to the findings.
4. `gcm::privacy` stays as a thin layer over the crate. `config`, `provider`, `status` and `paths` stay under ADR-002.

## Breaking changes in gcm 0.9.0

| Removed from the library | Replacement |
|---|---|
| `privacy::rules::CompiledRule` | none; `leakmask::Finding` names the matching rule |
| `privacy::rules::RuleEngine::matching_rules` | `leakmask::Scanner::scan` |
| `privacy::entropy` (`Charset`, `shannon_entropy`, `normalized_entropy`) | none |

ADR-002 lists these items as public API. They are removed because they expose engine internals and a type of the `regex` crate. No user outside gcm was found. `RuleEngine::compile`, `len` and `is_empty`, `rules::vendored`, `detect::*`, `Scanner`, `ScanError` and `SecretScanMode` are unchanged. The command line does not change.

## Alternatives

- **A second crate in the gcm repository:** the same dependency footprint and one PR for a change on both sides, but tags, CI and history shared with a CLI. It is the fallback if two repositories turn out to be a burden.
- **Keep consuming `gcm` without default features:** no work now, but the pragma and diff rules stay in the path of text that nobody trusts.

## Consequences

- (+) One engine for all consumers, and no way for a scanned text to ask for an exception.
- (+) The move itself changed no result: with `leakmask` 0.1, all results were identical to gcm 0.8.8. Since the pin of 0.2 they differ on purpose, because 0.2 finds more secrets. Since the pin of 0.4.2, harmless text such as links and code names also stays visible. The pin of 0.4.4 finds most codes and split secrets in links again. The pin of 0.5.0 adds private keys, JSON Web Tokens, `Bearer` values, passwords in links and tokens of more providers. `tests/secret_scan_compat.rs` pins the results of the current commit.
- (−) A change that affects both sides needs two PRs, and gcm gets a fix only when its pinned commit moves.
- (−) A dependency that exists only in Git blocks `cargo publish`. gcm has `publish = false`, so this has no effect today.
- (−) The confirmed defects of the engine moved with it. Fixing them comes before new detection and before another production consumer. The design document lists them and their state.
