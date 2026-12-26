//! The rule engine of the secret scan, a thin wrapper of [`leakmask::Scanner`].

use std::sync::OnceLock;

use leakmask::{RuleError, Scanner};

/// A compiled scanner. The assignment, entropy and keyword detectors are active
/// with every rule pack, also with an empty one.
#[derive(Debug)]
pub struct RuleEngine {
    scanner: Scanner,
}

impl RuleEngine {
    /// Parse and compile a TOML rule pack that replaces the vendored rules.
    /// Returns a clear, rule-attributed error (never panics) when the TOML is
    /// invalid or any regex fails to compile.
    pub fn compile(toml_src: &str) -> Result<Self, String> {
        Self::from_build(
            Scanner::builder()
                .without_builtin_rules()
                .rules_toml(toml_src)
                .build(),
        )
    }

    fn from_build(built: Result<Scanner, RuleError>) -> Result<Self, String> {
        built
            .map(|scanner| Self { scanner })
            .map_err(|e| e.to_string())
    }

    pub(super) fn scanner(&self) -> &Scanner {
        &self.scanner
    }

    /// The number of rules in the pack.
    pub fn len(&self) -> usize {
        self.scanner.rule_count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The process-wide engine with the built-in rules of `leakmask`, compiled at
/// most once.
pub fn vendored() -> Result<&'static RuleEngine, String> {
    static ENGINE: OnceLock<RuleEngine> = OnceLock::new();
    if let Some(engine) = ENGINE.get() {
        return Ok(engine);
    }
    let engine = RuleEngine::from_build(Scanner::new())?;
    Ok(ENGINE.get_or_init(|| engine))
}
