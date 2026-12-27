//! The secret scan of `gcm resolve`: what the provider gets, and which of its
//! answers can be used.
//!
//! A conflict can cut a secret in two, for example when both sides change one
//! line of a private key. Each side is therefore scanned as the complete file,
//! and the findings are then cut from the conflicts and from the lines around
//! them.

use std::ops::Range;

use gcm::privacy::detect::{merge_ranges, REDACTION_MARKER};
use gcm::privacy::SecretScanMode;

use crate::error::GcmError;
use crate::privacy::Privacy;
use crate::provider::ResolveContext;

use super::markers::{ConflictFile, Hunk};

/// How a model can repeat the marker, in lowercase.
const MARKER_START: &str = "[redacted";

/// The copy of `file` that can be sent. In abort mode, any secret in the file
/// is an error.
pub(super) fn prepare_file(
    file: &ConflictFile,
    privacy: &Privacy,
) -> Result<ConflictFile, GcmError> {
    let mut safe = file.clone();
    if privacy.secret_scan_mode() == SecretScanMode::Off {
        return Ok(safe);
    }
    let mut context_cuts: Vec<Vec<Range<usize>>> = vec![Vec::new(); file.context_lines.len()];
    for side in [Side::Ours, Side::Theirs, Side::Base] {
        let (text, parts) = side_text(file, side);
        let ranges = privacy.secret_ranges(&text);
        if privacy.secret_scan_mode() == SecretScanMode::Abort && !ranges.is_empty() {
            return Err(GcmError::SecretDetected {
                count: ranges.len(),
            });
        }
        for (part, span) in parts {
            let cuts = cuts_in(&ranges, &span);
            match part {
                Part::Context(i) => context_cuts[i].extend(cuts),
                Part::Hunk(i) => side.set(&mut safe.hunks[i], cut(&text[span], cuts)),
            }
        }
    }
    for (line, cuts) in safe.context_lines.iter_mut().zip(context_cuts) {
        *line = cut(line, cuts);
    }
    Ok(safe)
}

/// Scans each text of a request once more, for text that is not from the file:
/// the path, and in a retry the previous answer.
pub(super) fn prepare_request(
    ctx: ResolveContext,
    privacy: &Privacy,
) -> Result<ResolveContext, GcmError> {
    let mut hunks = ctx.hunks;
    for hunk in &mut hunks {
        hunk.base = hunk
            .base
            .take()
            .map(|text| privacy.scan_text(text))
            .transpose()?;
        hunk.ours = privacy.scan_text(std::mem::take(&mut hunk.ours))?;
        hunk.theirs = privacy.scan_text(std::mem::take(&mut hunk.theirs))?;
    }
    Ok(ResolveContext {
        path: privacy.scan_text(ctx.path)?,
        hunks,
        style_context: privacy.scan_text(ctx.style_context)?,
        temperature: ctx.temperature,
    })
}

/// Whether `answer` holds a redaction marker that the conflict does not have.
/// Such an answer would replace a real value in the file with the marker.
pub(super) fn answer_holds_marker(answer: &str, hunk: &Hunk, privacy: &Privacy) -> bool {
    let count = |text: &str| text.to_ascii_lowercase().matches(MARKER_START).count();
    privacy.secret_scan_mode() == SecretScanMode::Redact
        && count(answer) > count(&hunk.ours) + count(&hunk.theirs)
}

#[derive(Clone, Copy)]
enum Side {
    Ours,
    Theirs,
    Base,
}

impl Side {
    fn get(self, hunk: &Hunk) -> &str {
        match self {
            Side::Ours => &hunk.ours,
            Side::Theirs => &hunk.theirs,
            Side::Base => hunk.base.as_deref().unwrap_or_default(),
        }
    }

    fn set(self, hunk: &mut Hunk, text: String) {
        match self {
            Side::Ours => hunk.ours = text,
            Side::Theirs => hunk.theirs = text,
            Side::Base => hunk.base = hunk.base.is_some().then_some(text),
        }
    }
}

/// A part of the file, with its index in [`ConflictFile`].
enum Part {
    Context(usize),
    Hunk(usize),
}

/// The file as one side has it, and where each part is in that text.
fn side_text(file: &ConflictFile, side: Side) -> (String, Vec<(Part, Range<usize>)>) {
    let mut text = String::new();
    let mut parts = Vec::new();
    let mut context = file.context_lines.iter().enumerate();
    let mut line_no = 1;
    let mut push_context = |count: usize, text: &mut String, parts: &mut Vec<_>| {
        for (i, line) in context.by_ref().take(count) {
            let start = text.len();
            text.push_str(line);
            parts.push((Part::Context(i), start..text.len()));
            text.push('\n');
        }
    };
    for (i, hunk) in file.hunks.iter().enumerate() {
        push_context(hunk.start_line - line_no, &mut text, &mut parts);
        let start = text.len();
        text.push_str(side.get(hunk));
        parts.push((Part::Hunk(i), start..text.len()));
        line_no = hunk.end_line + 1;
    }
    push_context(usize::MAX, &mut text, &mut parts);
    (text, parts)
}

/// The parts of `ranges` inside `span`, relative to its start.
fn cuts_in(ranges: &[Range<usize>], span: &Range<usize>) -> Vec<Range<usize>> {
    ranges
        .iter()
        .map(|r| r.start.max(span.start)..r.end.min(span.end))
        .filter(|r| r.start < r.end)
        .map(|r| r.start - span.start..r.end - span.start)
        .collect()
}

/// `text` with the marker in place of each cut.
fn cut(text: &str, cuts: Vec<Range<usize>>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut end = 0;
    for r in merge_ranges(cuts) {
        out.push_str(&text[end..r.start]);
        out.push_str(REDACTION_MARKER);
        end = r.end;
    }
    out.push_str(&text[end..]);
    out
}

#[cfg(test)]
mod tests {
    use super::super::markers::parse;
    use super::*;

    const TOKEN: &str = concat!("ghp", "_0123456789abcdefghijklmnopqrstuvwxyz");

    fn conflict(before: &str, ours: &str, theirs: &str, after: &str) -> ConflictFile {
        let text = format!(
            "{before}<<<<<<< HEAD\n{ours}||||||| base\nold = 1\n=======\n{theirs}>>>>>>> feature\n{after}"
        );
        parse("f.txt".to_string(), &text)
    }

    fn sent(file: &ConflictFile) -> String {
        let hunks = file
            .hunks
            .iter()
            .map(|h| format!("{}{}{:?}", h.ours, h.theirs, h.base));
        file.context_lines.iter().cloned().chain(hunks).collect()
    }

    /// Invented lines with the shape of private key content.
    fn key_lines(count: usize) -> Vec<String> {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut state = 7u64;
        let mut line = || {
            let next = |_| {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                ALPHABET[(state >> 58) as usize] as char
            };
            (0..64).map(next).collect()
        };
        (0..count).map(|_| line()).collect()
    }

    #[test]
    fn secrets_around_and_in_a_conflict_are_cut() {
        let line = format!("token = {TOKEN}\n");
        let file = conflict(&line, "a = 1\n", &line, &format!("end = 2\n{line}"));
        let safe = prepare_file(&file, &Privacy::with_mode(SecretScanMode::Redact)).unwrap();
        let marked = format!("token = {REDACTION_MARKER}");
        assert_eq!(safe.context_lines, [&marked, "end = 2", &marked]);
        assert_eq!(safe.hunks[0].ours, "a = 1\n");
        assert_eq!(safe.hunks[0].theirs, format!("{marked}\n"));

        let same = prepare_file(&file, &Privacy::with_mode(SecretScanMode::Off)).unwrap();
        assert_eq!(sent(&same), sent(&file));
    }

    #[test]
    fn a_private_key_that_a_conflict_cuts_stays_hidden() {
        let key = key_lines(9);
        let begin = concat!("-----BEGIN PRIVATE", " KEY-----\n");
        let end = concat!("-----END PRIVATE", " KEY-----\n");
        let file = conflict(
            &format!("{begin}{}\n", key[..4].join("\n")),
            &format!("{}\n", key[4]),
            &format!("{}\n", key[5]),
            &format!("{}\n{end}", key[6..].join("\n")),
        );
        let safe = prepare_file(&file, &Privacy::with_mode(SecretScanMode::Redact)).unwrap();
        let sent = sent(&safe);
        assert!(key.iter().all(|line| !sent.contains(line)), "{sent}");
    }

    #[test]
    fn abort_stops_for_a_secret_outside_the_conflict() {
        let file = conflict("a = 1\n", "b = 1\n", "b = 2\n", &format!("t = {TOKEN}\n"));
        let result = prepare_file(&file, &Privacy::with_mode(SecretScanMode::Abort));
        assert!(matches!(result, Err(GcmError::SecretDetected { count: 1 })));
    }

    #[test]
    fn a_new_marker_in_an_answer_is_found() {
        let privacy = Privacy::with_mode(SecretScanMode::Redact);
        let plain = &conflict("", "a = 1\n", "a = 2\n", "").hunks[0];
        let own = &conflict("", "a = [REDACTED]\n", "a = 2\n", "").hunks[0];
        assert!(!answer_holds_marker("a = 2\n", plain, &privacy));
        assert!(answer_holds_marker(
            "a = [REDACTED: secret]\n",
            plain,
            &privacy
        ));
        assert!(answer_holds_marker("a = [redacted]\n", plain, &privacy));
        assert!(!answer_holds_marker("a = [REDACTED]\n", own, &privacy));
    }
}
