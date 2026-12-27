//! Secret detection with the policy of gcm.
//!
//! The `leakmask` crate finds the secrets. [`super::policy`] then removes the
//! findings that gcm does not report.

use std::ops::Range;

use leakmask::Scan;

use super::policy;
use super::rules::RuleEngine;

pub use leakmask::merge_ranges;

/// What [`redact_secrets`] writes in place of a secret.
pub const REDACTION_MARKER: &str = "[REDACTED: secret]";

/// All detected secret spans in `text`, merged and sorted.
pub fn secret_ranges(text: &str, engine: &RuleEngine) -> Vec<Range<usize>> {
    scan(text, engine).ranges()
}

/// Redact every detected span with a fixed marker.
pub fn redact_secrets(text: &str, engine: &RuleEngine) -> String {
    scan(text, engine).redact(REDACTION_MARKER).into_owned()
}

fn scan<'a>(text: &'a str, engine: &'a RuleEngine) -> Scan<'a> {
    let mut scan = engine.scanner().scan(text);
    policy::apply(text, &mut scan);
    scan
}
