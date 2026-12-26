//! Integration tests that exercise the public `gcm` privacy API as an external
//! consumer would.

use std::collections::HashMap;

use gcm::privacy::{detect, rules, ScanError, Scanner, SecretScanMode};

#[test]
fn external_consumer_compiles_engine_and_scans_text() {
    let engine = rules::vendored().expect("vendored rule pack parses");
    let text = "token=ghp_abcdefghijklmnopqrstuvwxyz123456\nAWS=AKIAABCDEFGHIJKLMNOP\n";

    let ranges = detect::secret_ranges(text, engine);
    assert!(!ranges.is_empty());

    let redacted = detect::redact_secrets(text, engine);
    assert!(!redacted.contains("ghp_abcdefghijklmnopqrstuvwxyz123456"));
    assert!(!redacted.contains("AKIAABCDEFGHIJKLMNOP"));
}

#[test]
fn abort_mode_from_caller_supplied_env_map() {
    let env = HashMap::from([("GCM_SECRET_SCAN".to_string(), "abort".to_string())]);
    let mode = SecretScanMode::resolve_with(None, |k| env.get(k).cloned())
        .expect("mode resolves from provided map");
    assert_eq!(mode, SecretScanMode::Abort);

    let engine = rules::vendored().expect("vendored rule pack parses");
    let scanner = Scanner::new(mode, engine);
    let err = scanner.scan("API_KEY=supersecret12345\n".to_string());

    assert!(matches!(err, Err(ScanError::SecretDetected { count: 1 })));
}

/// The value matches no other detector, so the test fails if the custom rule is
/// ignored. The vendored token shows that a custom pack replaces the vendored one.
#[test]
fn custom_rule_pack_replaces_the_vendored_rules() {
    let pack = r#"
[[rules]]
id = "acme-key"
regex = 'acme_[0-9a-f]{12}'
"#;
    let engine = rules::RuleEngine::compile(pack).expect("custom pack compiles");
    assert_eq!(engine.len(), 1);

    let custom = "see acme_0123456789ab\n";
    let vendored = "see AKIAABCDEFGHIJKLMNOP\n";
    assert_eq!(detect::secret_ranges(custom, &engine), vec![4..21]);
    assert!(detect::secret_ranges(vendored, &engine).is_empty());

    let default = rules::vendored().expect("vendored rule pack parses");
    assert!(detect::secret_ranges(custom, default).is_empty());
    assert_eq!(detect::secret_ranges(vendored, default), vec![4..24]);
}

/// Kept from 0.8.8: this pack has a field that no version reads.
#[test]
fn custom_rule_pack_with_an_unknown_field_compiles() {
    let pack = r#"
[[rules]]
id = "custom_api_key"
keywords = ["my_api_key"]
regex = "(?i)api[_-]?key\\s*=\\s*[A-Za-z0-9]{10,}"
min_length = 8
entropy = 2.5
"#;

    let engine = rules::RuleEngine::compile(pack).expect("custom pack compiles");
    let ranges = detect::secret_ranges("my_api_key=abcd1234EFGH\n", &engine);
    assert_eq!(ranges.len(), 1);
}

#[test]
fn scan_error_is_std_error() {
    fn accepts_error(_: &dyn std::error::Error) {}

    let err: ScanError = ScanError::InvalidMode {
        value: "panic".to_string(),
    };
    accepts_error(&err);
}
