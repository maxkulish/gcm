# Design and plan: a standalone secret scanner crate

**Status:** Approved for phases 1 and 2 on 2026-12-26. Later phases need their own approval.
**Decision record:** [ADR-003](../adrs/003-standalone-secret-scanner-crate.md)
**Baseline:** gcm 0.8.8, `main` at `1221603`
**Builds on:** CLO-514 (engine), CLO-595 (library API), CLO-598 (outside consumer check)

## 1. Summary

gcm has a secret scanner of about 1,000 lines with tests. Its engine depends only on `regex`, `serde` and `toml`. Other projects need the same detection, and one of them must mask credentials in chat messages before it saves them.

The engine moves to its own crate, [`leakmask`](https://github.com/maxkulish/leakmask), and gcm becomes its first user. The extraction keeps every result identical, including the defects. Those defects are the next milestone, before any other production consumer and before any new kind of secret.

## 2. What moves

| Code in gcm 0.8.8 | Goes to `leakmask` | Stays in gcm |
|---|---|---|
| `detect.rs` | rule pass, assignment and entropy pass, keyword pass, range merging, redaction | allow pragma, diff metadata, ignored paths: `src/privacy/policy.rs` |
| `entropy.rs` | all, private | - |
| `rules.rs`, `rules.toml` | 13 rules and their compilation | `RuleEngine` as a wrapper |
| `mod.rs`, `facade.rs` | - | modes, `GCM_SECRET_SCAN`, messages, `.gcmignore` |

## 3. Architecture

| | A. Second crate in the gcm repository | B. Own repository | C. Keep `gcm` without default features |
|---|---|---|---|
| Versions | own version, but tags and CI shared with the CLI | own version, tags and CI | a scanner fix needs a gcm release |
| What a consumer gets | only the scanner; Cargo clones the whole gcm repository | only the scanner | also `config`, `provider`, `status` and `paths` |
| Other crates in the build | 21 | 21 | 33 |
| A change that affects both | one PR | two PRs | one PR |
| Policy boundary | enforced by the crate | enforced by the crate | the pragma and diff rules stay in the default path |

**Decision: B**, as a Git dependency pinned by commit. The crate is not on crates.io.

## 4. Boundary and API

```rust
let scanner = leakmask::Scanner::new()?;     // built-in rules; Clone + Send + Sync
let scan = scanner.scan(text);               // holds the findings together with `text`
scan.is_clean();
scan.findings();                             // range, category, detector, rule id
scan.redact("****");
scanner.reject(text)?;                       // Err(SecretsFound { count })

let scanner = leakmask::Scanner::builder()   // application rules, added to the built-in ones
    .rules_toml(pack)
    .build()?;
```

- **Source-bound redaction.** `Scan` borrows the text that it belongs to, and only `Scan` can redact. A finding cannot be applied to another text.
- **Detection pass.** Each finding names its `Detector`: `Rule`, `NamedAssignment`, `EntropyAssignment` or `Keyword`. The `Category` is not enough for a policy: gcm keeps a match of the `generic-api-key` rule on a diff metadata line and drops a match of the keyword pass, and both are a `NamedCredential`.
- **Policy is caller code.** `Scan::retain` removes findings before the merge. gcm uses it for the pragma, metadata lines and ignored paths. The crate has no such exception, so scanned text cannot ask for one.
- **`without_builtin_rules`** leaves out the provider rules only. The other three detectors stay active, as with a custom pack in gcm 0.8.8.
- **Diagnostics.** `Debug` and `Display` of all types hold no scanned text. The output of `redact` holds every secret that the scanner did not find.
- **Unknown fields in a rule pack are ignored**, as in gcm 0.8.8. A misspelled `entropy` has no effect and gives no error.

This boundary removes the deliberate exceptions. It does not make detection immune to input: section 6 lists texts that hide a secret from the detectors themselves.

## 5. gcm 0.9.0

- Unchanged: CLI flags, messages, exit codes, the marker `[REDACTED: secret]`, `SecretScanMode`, `ScanError`, `Scanner`, `detect::{secret_ranges, redact_secrets, merge_ranges}`, `rules::{RuleEngine, vendored}` with `compile`, `len` and `is_empty`.
- **Breaking:** `rules::CompiledRule`, `RuleEngine::matching_rules` and the `entropy` module are gone. ADR-002 lists them as public API. They exposed a type of the `regex` crate and engine internals, and no outside user was found.
- Rollback: revert one PR.

**Evidence of identical results** (`leakmask` 0.1 against gcm 0.8.8):

| Check | Result |
|---|---|
| gcm 0.8.8 and the new code side by side, 300,000 generated documents, 231,484 with secrets | 0 differences |
| the same for each of the 353 commits of the gcm history, 3,586 findings | 0 differences |
| `tests/secret_scan_compat.rs`: reference values for the vendored, a custom and an empty pack, computed on 0.8.8 at that time and on the pinned `leakmask` commit since 0.2 | pass; the test fails if any of the three policy rules is removed |

## 6. Known defects of leakmask 0.1 and gcm

All were confirmed on gcm 0.8.8. `leakmask` 0.2 fixes the first three groups. Versions 0.3 and 0.4 fix the last group. gcm uses 0.4.4, which has all of these fixes. The regression tests are in `tests/redaction.rs` of `leakmask`.

| Group | Cases |
|---|---|
| The secret stays visible | a short value after one keyword hides another keyword; one keyword value per line; the same keyword twice; repeated characters after an `sk-` or `xai-` key; unquoted value inside a line that starts with a digit; JSON inside a JSON string; an early comma; a token directly after a Cyrillic letter |
| The end stays visible | **Slack tokens of real length** (24 characters of a user token); GitLab routable tokens; a password with `,` `;` `)` a quote or an escaped quote; values that only the generic rule finds, after `.` or `!` |
| The output breaks | the opening quote is replaced and the closing quote stays |
| Harmless text is replaced | numeric ids, links, code identifiers, `max_tokens`, branch names that start with `sk-` |

Speed is not a defect, but it is known: a Unicode `\b` in the rules makes text with Cyrillic letters about 30 times slower than an ASCII `\b`.

## 7. Plan

| Phase | Content | State |
|---|---|---|
| 1. Extract | `leakmask` 0.1 with the engine of gcm 0.8.8 | approved |
| 2. gcm uses it | gcm 0.9.0; the old engine is deleted in the same PR | approved |
| **3a. Correctness fixes** | the defects of section 6 | fixed in `leakmask` 0.2 to 0.4; gcm uses 0.4.4 |
| 3b. Public token formats | JWT, `Bearer`, private keys, connection URLs, more providers | separate decision with its own acceptance criteria |
| Later | hint words in other languages, personal data, model-based detection | deferred |

Rules for the later phases:

- No other production consumer before 3a is done.
- gcm takes a change of detection only after a comparison on real gcm diffs.
- A consumer that has its own masking today keeps it until the corrected engine is available.

## 8. Libraries and rules

Two libraries ran on 40 synthetic secrets and 18 harmless texts, written to find gaps in this engine. The numbers compare the engines on these samples only.

| | Secrets found | Harmless text changed | Notes |
|---|---|---|---|
| gcm 0.8.8 | 10 | 9 | |
| `redact-secret` 0.1.0-beta.15, MIT | 17 | 0 | finds most token formats that this engine misses, and no named password |
| `rustleaks-core` 0.4.0, MIT and others | 9 | 0 | 548 rules, needs Rust 1.97 |

Neither replaces the engine, because neither found a named password such as `DB_PASSWORD=...`. Other libraries were not run. `redact-secret` is worth another look when it reaches 1.0.

**Licence.** `leakmask` is Apache-2.0. Each of the 13 rules was compared with gitleaks (MIT) and Kingfisher (Apache-2.0) at their last revisions before the transcription on 2026-06-23. The Kingfisher files in question are not on its list of rules from other projects. `THIRD_PARTY.md` in `leakmask` holds the table and the notices. Newer Kingfisher releases also carry CC-BY-SA-4.0 material.
