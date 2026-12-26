//! Pins the secret scan to the behaviour of gcm 0.8.8, the last version with
//! its own engine.
//!
//! The reference values were computed by running this file on commit 1221603.
//! It uses only public API that exists there, so the run can be repeated. A
//! deliberate change of detection must update the values in the same commit.

use std::ops::Range;

use gcm::privacy::{detect, rules, ScanError, Scanner, SecretScanMode};

const DOCUMENTS: usize = 4_000;

const CUSTOM_PACK: &str = r#"
[[rules]]
id = "acme-key"
regex = 'acme_([0-9a-f]{12})'

[[rules]]
id = "acme-strong"
regex = 'strong-[0-9a-z]{8,}'
entropy = 2.5
min_digits = 2
"#;

/// Provider tokens are split with `concat!`, so that GitHub push protection
/// does not see them.
const PARTS: &[&str] = &[
    "\n",
    "\n",
    "\r\n",
    " ",
    " ",
    "+",
    "-",
    "\t",
    ",",
    ";",
    ")",
    "}",
    "{",
    "\"",
    "'",
    "\\\"",
    "=",
    ": ",
    "diff --git a/src/main.rs b/src/main.rs\n",
    "diff --git a/Cargo.lock b/Cargo.lock\n",
    "diff --git a/fixtures/x b/fixtures/x\n",
    "diff --git a/old\n",
    "--- a/x\n",
    "+++ ",
    "@@ -1,2 +1,2 @@ ",
    "index 0123abc..789def0 100644\n",
    "rename to ",
    "new file mode 100644\n",
    " # gcm:allow",
    " // gcm:allow",
    " # gcm:allow\n",
    " // gcm:allow\n",
    "password",
    "\"password\": \"",
    "token",
    "secret=",
    "api_key = ",
    "ACCESS_KEY: ",
    "passwd=",
    "auth: ",
    "GITLAB=",
    "cabinet_id: ",
    "const ",
    "x",
    "1234567890123456",
    "abcdefgh",
    "hunter2hunter2",
    "3cjcjg988jrskbxx",
    "Zx9Q2mLkP0wEr5Ty8UiO",
    "550e8400-e29b-41d4-a716-446655440000",
    "a94a8fe5ccb19ba61c4c0873d391e987982fbbd3",
    "AKIAIOSFODNN7EXAMPLE",
    concat!("AIza", "SyA1234567890abcdefghijklmnopqrstuv"),
    concat!("ghp", "_0123456789abcdefghijklmnopqrstuvwxyz"),
    concat!("github", "_pat_11ABCDE0123456789abcdefghij"),
    concat!("glpat", "-ABCDEFGH1234ijklmnop"),
    concat!("glptt", "-0123456789abcdef0123456789abcdef01234567"),
    concat!("GR13", "48941ABCDEFGH1234ijklmnop"),
    concat!("xox", "b-123456789012-abcdefghijklmnop"),
    concat!("sk", "_live_0123456789abcdefghijABCD"),
    concat!("sk", "-ant-api03-abcDEF0123456789ghiJKLmno"),
    concat!("sk", "-abcDEF0123456789ghiJKLmnopQRS"),
    concat!("xai", "-abcDEF0123456789ghiJKLmnopQRS"),
    "acme_0123456789ab",
    "strong-a1b2c3d4",
    "strong-aaaaaaaa",
    "ключ",
    "пароль: ",
    "🔐",
    "\u{a0}",
];

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// FNV-1a, because the hasher of the standard library is not stable.
struct Digest(u64);

impl Digest {
    fn add(&mut self, bytes: &[u8]) {
        for byte in bytes.iter().chain(&[0xff]) {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// Scans generated documents and returns the number of documents with secrets,
/// the number of secrets, and a digest of all ranges and redacted texts.
fn summary(engine: &rules::RuleEngine) -> (usize, usize, u64) {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut digest = Digest(0xcbf2_9ce4_8422_2325);
    let (mut documents, mut secrets) = (0, 0);
    for _ in 0..DOCUMENTS {
        let text: String = (0..1 + random.below(24))
            .map(|_| PARTS[random.below(PARTS.len())])
            .collect();
        let ranges: Vec<Range<usize>> = detect::secret_ranges(&text, engine);
        documents += usize::from(!ranges.is_empty());
        secrets += ranges.len();
        for range in &ranges {
            digest.add(&(range.start as u64).to_le_bytes());
            digest.add(&(range.end as u64).to_le_bytes());
        }
        digest.add(detect::redact_secrets(&text, engine).as_bytes());

        let aborted = Scanner::new(SecretScanMode::Abort, engine).scan(text.clone());
        match ranges.len() {
            0 => assert_eq!(aborted, Ok(text)),
            count => assert_eq!(aborted, Err(ScanError::SecretDetected { count })),
        }
    }
    (documents, secrets, digest.0)
}

#[test]
fn vendored_rules_behave_as_in_0_8_8() {
    let engine = rules::vendored().unwrap();
    assert_eq!(engine.len(), 13);
    assert_eq!(summary(engine), (2900, 5719, 10989177849631446686));
}

#[test]
fn custom_pack_behaves_as_in_0_8_8() {
    let engine = rules::RuleEngine::compile(CUSTOM_PACK).unwrap();
    assert_eq!(engine.len(), 2);
    assert_eq!(summary(&engine), (1894, 2560, 5858219427077474250));
}

#[test]
fn empty_pack_behaves_as_in_0_8_8() {
    let engine = rules::RuleEngine::compile("").unwrap();
    assert!(engine.is_empty());
    assert_eq!(summary(&engine), (1256, 1444, 13660190722436124037));
}

#[test]
fn rule_errors_read_as_in_0_8_8() {
    let error = |pack| rules::RuleEngine::compile(pack).unwrap_err();
    assert!(error("[[rules").starts_with("secret rule pack: invalid TOML: "));
    assert!(error("[[rules]]\nid = \"broken\"\nregex = \"(\"")
        .starts_with("secret rule 'broken': invalid regex: "));
}
