//! What gcm leaves out of the findings of the scanner: lines with an allow
//! pragma, diff metadata, and random-looking values in machine files.
//!
//! The scanner itself has none of these exceptions, because its other users
//! scan text that they do not trust.

use leakmask::{Detector, Scan};

/// Inline pragmas that mute detection on a line.
const PRAGMAS: &[&str] = &["# gcm:allow", "// gcm:allow"];

/// Removes the findings that gcm does not report for the diff or text `text`,
/// which must be the scanned text.
pub(super) fn apply(text: &str, scan: &mut Scan<'_>) {
    if scan.is_clean() {
        return;
    }
    let mut lines = Lines::new(text);
    scan.retain(|finding| {
        let line = lines.at(finding.range.start);
        match finding.detector {
            _ if line.muted => false,
            Detector::Rule => true,
            _ if line.metadata => false,
            Detector::EntropyAssignment => !line.entropy_ignored,
            _ => true,
        }
    });
}

/// Policy facts of one line.
#[derive(Clone, Copy, Default)]
struct Line {
    end: usize,
    /// The line ends with a pragma. A pragma inside the line has no effect, so
    /// quoted text cannot suppress a real secret.
    muted: bool,
    metadata: bool,
    entropy_ignored: bool,
}

/// Walks the lines of a text once, for findings in the order of their start.
struct Lines<'t> {
    rest: std::str::SplitInclusive<'t, char>,
    path: Option<String>,
    current: Line,
}

impl<'t> Lines<'t> {
    fn new(text: &'t str) -> Self {
        Self {
            rest: text.split_inclusive('\n'),
            path: None,
            current: Line::default(),
        }
    }

    /// The line that contains the byte `offset`.
    fn at(&mut self, offset: usize) -> Line {
        while offset >= self.current.end {
            let Some(line) = self.rest.next() else { break };
            update_diff_path(line, &mut self.path);
            let trimmed = line.trim_end();
            self.current = Line {
                end: self.current.end + line.len(),
                muted: PRAGMAS.iter().any(|p| trimmed.ends_with(p)),
                metadata: is_diff_metadata(line),
                entropy_ignored: self.path.as_deref().is_some_and(entropy_path_ignored),
            };
        }
        self.current
    }
}

/// Diff lines whose content must not be scanned by the generic detector.
fn is_diff_metadata(line: &str) -> bool {
    let t = line.trim_end_matches(['\n', '\r']);
    t.starts_with("diff --git ")
        || t.starts_with("index ")
        || t.starts_with("similarity index ")
        || t.starts_with("@@ ")
        || t.starts_with("+++ ")
        || t.starts_with("--- ")
        || t.starts_with("new file mode ")
        || t.starts_with("deleted file mode ")
        || t.starts_with("rename from ")
        || t.starts_with("rename to ")
}

/// Track the current file path from a `diff --git a/<p> b/<p>` header (robust
/// to deleted files, which emit `+++ /dev/null`).
fn update_diff_path(line: &str, current: &mut Option<String>) {
    let t = line.trim_end_matches(['\n', '\r']);
    if let Some(rest) = t.strip_prefix("diff --git ") {
        // rest = "a/<path> b/<path>"; take the b/ side, fall back to a/.
        if let Some(b_idx) = rest.rfind(" b/") {
            *current = Some(rest[b_idx + 3..].to_string());
        } else if let Some(a) = rest.strip_prefix("a/") {
            *current = Some(a.split(" b/").next().unwrap_or(a).to_string());
        }
    }
}

/// Default ignore-set for the *generic-entropy* detector only: high-noise
/// machine files where random-looking strings are almost never secrets.
fn entropy_path_ignored(path: &str) -> bool {
    let base = path.rsplit('/').next().unwrap_or(path);
    base.ends_with(".min.js")
        || base.ends_with(".lock")
        || base == "package-lock.json"
        || base == "yarn.lock"
        || base == "Cargo.lock"
        || base == "pnpm-lock.yaml"
        || base == "composer.lock"
        || base == "Gemfile.lock"
        || base == "poetry.lock"
        || path.contains("testdata/")
        || path.contains("fixtures/")
        || path.contains("__snapshots__/")
}

#[cfg(test)]
mod tests {
    use super::super::{detect::secret_ranges, rules};

    fn detects(text: &str) -> bool {
        !secret_ranges(text, rules::vendored().unwrap()).is_empty()
    }

    // AC4: pragma mutes the line.
    #[test]
    fn ac4_pragma_mutes_detection() {
        assert!(!detects(
            "token = ghp_0123456789abcdefghijklmnopqrstuvwxyz # gcm:allow"
        ));
        assert!(!detects(
            r#"const k = "sk-abcDEF0123456789ghiJKLmnopQRS"; // gcm:allow"#
        ));
    }

    // AC4 precision: the pragma mutes only when the line ENDS with it, so the
    // literal "# gcm:allow" buried mid-line cannot silently suppress a real
    // secret elsewhere on the same line.
    #[test]
    fn pragma_only_mutes_at_end_of_line() {
        let secret = "ghp_0123456789abcdefghijklmnopqrstuvwxyz";
        let line = format!(r#"note = "see # gcm:allow"; token = {secret}"#);
        assert!(detects(&line), "mid-line pragma text must not suppress");
    }

    #[test]
    fn git_metadata_hex_not_detected() {
        assert!(!detects("index 0123abc..789def0 100644"));
    }

    #[test]
    fn precise_rule_in_lockfile_still_detected() {
        // A real glpat- inside package-lock.json is caught by its precise rule
        // even though the generic-entropy detector is disabled there. Token
        // assembled via concat! to avoid GitHub push-protection on the fixture.
        let token = concat!("glpat", "-ABCDEFGH1234ijklmnop");
        let diff = format!(
            "diff --git a/package-lock.json b/package-lock.json\n+  \"token\": \"{token}\"\n"
        );
        assert!(detects(&diff));
    }

    #[test]
    fn deleted_lockfile_path_uses_diff_git_not_dev_null() {
        let diff = "diff --git a/package-lock.json b/package-lock.json\n--- a/package-lock.json\n+++ /dev/null\n-random_value = 3cjcjg988jrskbxx\n";
        assert!(!detects(diff));
    }

    #[test]
    fn metadata_and_ignored_paths_mute_only_their_own_detectors() {
        let lock = "diff --git a/Cargo.lock b/Cargo.lock\n";
        assert!(!detects(&format!("{lock}+GITLAB=3cjcjg988jrskbxx\n")));
        assert!(detects(&format!("{lock}+password=abcdefgh\n")));
        assert!(!detects("+++ password=abcdefgh\n"));
        assert!(detects("+++ AKIAIOSFODNN7EXAMPLE\n"));
    }

    #[test]
    fn each_line_has_its_own_policy() {
        let text = "a password=abcdefgh # gcm:allow\nb password=ijklmnop\n";
        let ranges = secret_ranges(text, rules::vendored().unwrap());
        assert_eq!(ranges.len(), 1);
        assert_eq!(&text[ranges[0].clone()], "ijklmnop");
    }

    // The pragma on a key line covers that line. On the BEGIN line it covers the
    // whole key.
    #[test]
    fn a_pragma_in_a_private_key_shows_only_its_own_line() {
        let first = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC7VJTUt9Us8cKB";
        let second = "k9VqpM2rTnW5yXzAeRt6UuIoP3sDfGh7JkLzXcVbNm1QwErTyUiOpAsDfGhJkL8Z";
        let end = "-----END PRIVATE KEY-----";
        let hidden = |text: &str| {
            let ranges = secret_ranges(text, rules::vendored().unwrap());
            [first, second, "Qw7ErTyU3io="].map(|line| {
                let start = text.find(line).unwrap();
                ranges
                    .iter()
                    .any(|r| r.start <= start && start + line.len() <= r.end)
            })
        };
        for pragma in ["# gcm:allow", "// gcm:allow"] {
            let key = format!("+{first} {pragma}\n+{second}\n+Qw7ErTyU3io=\n+{end}\n");
            assert_eq!(hidden(&key), [false, true, true]);
            let begin = "+-----BEGIN PRIVATE KEY-----";
            assert_eq!(hidden(&format!("{begin}\n{key}")), [true; 3]);
            assert_eq!(hidden(&format!("{begin} {pragma}\n{key}")), [false; 3]);
        }
    }
}
