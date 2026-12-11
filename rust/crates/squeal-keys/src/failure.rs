//! A failed check's fingerprint and summary (`state/fingerprint.ts`,
//! `describeFailure`; spec 001 D6) and the id its text is stored under
//! (`store/repos/results.ts`, `storeFailureText`; spec 001 D8).

use crate::digest::sha256_text;
use crate::js::{collapse_js_whitespace, is_js_whitespace, js_trim, utf16_len, utf16_slice};
use crate::json::stringify;
use crate::volatile::{TempRoots, strip_vt_control};
use serde_json::{Value, json};

/// Longest summary, in UTF-16 code units.
pub const SUMMARY_MAX_CHARS: usize = 300;
/// Room the first line keeps beside a diff or causes.
const LINE_MIN_CHARS: usize = 120;
/// Changed lines of a diff a summary keeps.
const DIFF_LINES: usize = 8;

/// A source location.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceLocation {
    pub path: String,
    pub line: i64,
    pub column: i64,
}

/// Where a file-level error happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Load,
    AfterTests,
    Setup,
}

/// One link of an error's cause chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cause {
    pub message: String,
    pub code: Option<String>,
}

/// The fields of a `CheckError` the fingerprint and summary read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckError {
    pub name: String,
    pub message: String,
    pub location: Option<SourceLocation>,
    pub diff: Option<String>,
    pub code: Option<String>,
    pub causes: Vec<Cause>,
    pub phase: Option<Phase>,
    pub recorder: Option<String>,
}

/// A failure's fingerprint and its concise summary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Described {
    pub fingerprint: String,
    pub summary: String,
}

/// Fingerprint and summary of a failed check: the first non-empty line of the
/// first error's message, normalized, with its location, else `fallback`.
/// `roots` masks temp paths (`TempRoots::new`).
pub fn describe_failure(
    roots: &TempRoots,
    errors: &[CheckError],
    fallback: Option<&SourceLocation>,
) -> Described {
    let Some(first) = errors.first() else {
        return Described {
            fingerprint: format!("fail @ {}", place(fallback)),
            summary: "failed without an error message".to_owned(),
        };
    };
    let line = first_line(&first.message);
    let location = first.location.as_ref().or(fallback);
    let prefix = match first.phase.unwrap_or(Phase::Load) {
        Phase::Load => "",
        Phase::AfterTests => "error after its tests ran: ",
        Phase::Setup => "setup failed: ",
    };
    let opening = if line.is_empty() {
        first.name.as_str()
    } else {
        line.as_str()
    };
    let text = with_causes(
        &format!("{prefix}{}", with_code(opening, first.code.as_deref())),
        &first.causes,
    );
    let more = errors.len() - 1;
    let summary = match more {
        0 => text,
        1 => format!("{text} (1 more error)"),
        n => format!("{text} ({n} more errors)"),
    };
    let recorder = errors.iter().find_map(|e| e.recorder.as_deref());
    let diff = first.diff.as_deref().and_then(diff_text);
    Described {
        fingerprint: format!(
            "{}: {} @ {}",
            first.name,
            roots.normalize(&line),
            place(location)
        ),
        summary: with_recorder(&with_diff(&summary, diff.as_deref()), recorder),
    }
}

fn place(location: Option<&SourceLocation>) -> String {
    location.map_or_else(
        || "?".to_owned(),
        |l| format!("{}:{}:{}", l.path, l.line, l.column),
    )
}

/// Lines as `split(/\r?\n/)` gives them.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l))
}

fn first_line(text: &str) -> String {
    let stripped = strip_vt_control(text);
    let line = lines(&stripped)
        .find(|l| !js_trim(l).is_empty())
        .unwrap_or("");
    collapse_js_whitespace(line)
}

/// `text` cut to at most `max` UTF-16 code units, ending in `...` when cut (`cap`).
pub fn cap(text: &str, max: usize) -> String {
    let length = utf16_len(text);
    if length <= max {
        return text.to_owned();
    }
    // `slice(0, max - 3)`: a negative end counts from the end.
    let end = if max >= 3 {
        max - 3
    } else {
        length.saturating_sub(3 - max)
    };
    format!("{}...", utf16_slice(text, 0, end))
}

/// `text (CODE)`, unless the text already names the code.
pub fn with_code(text: &str, code: Option<&str>) -> String {
    match code {
        Some(code) if !text.contains(code) => format!("{text} ({code})"),
        _ => text.to_owned(),
    }
}

/// One link of a cause chain as Squeal prints it.
pub fn cause_text(cause: &Cause) -> String {
    let message = if cause.message.is_empty() {
        cause.code.as_deref().unwrap_or("")
    } else {
        cause.message.as_str()
    };
    with_code(message, cause.code.as_deref())
}

fn with_causes(text: &str, causes: &[Cause]) -> String {
    if causes.is_empty() {
        return text.to_owned();
    }
    let chain: String = causes
        .iter()
        .map(|c| format!("; cause: {}", cause_text(c)))
        .collect();
    let shown = cap(
        &chain,
        SUMMARY_MAX_CHARS - utf16_len(text).min(LINE_MIN_CHARS),
    );
    format!(
        "{}{shown}",
        cap(text, SUMMARY_MAX_CHARS - utf16_len(&shown))
    )
}

fn with_recorder(summary: &str, recorder: Option<&str>) -> String {
    let Some(recorder) = recorder else {
        return summary.to_owned();
    };
    let note = cap(
        &format!("; ran under Squeal's recorder in NODE_OPTIONS: {recorder}"),
        SUMMARY_MAX_CHARS / 2,
    );
    format!(
        "{}{note}",
        cap(summary, SUMMARY_MAX_CHARS - utf16_len(&note))
    )
}

/// `- X` or `+ X`: a sign, a space, then no whitespace (`/^- \S/`).
fn legend_line(line: &str, sign: char) -> bool {
    let mut chars = line.chars();
    chars.next() == Some(sign)
        && chars.next() == Some(' ')
        && chars.next().is_some_and(|c| !is_js_whitespace(c))
}

/// A diff's legend and first changed lines on one line; `None` with no changed line.
fn diff_text(diff: &str) -> Option<String> {
    let stripped = strip_vt_control(diff);
    let all: Vec<&str> = lines(&stripped).collect();
    let legend: Vec<&str> = all.iter().take(2).map(|l| js_trim(l)).collect();
    let labelled = legend_line(legend.first().copied().unwrap_or(""), '-')
        && legend_line(legend.get(1).copied().unwrap_or(""), '+');
    let body = if labelled { &all[2..] } else { &all[..] };
    let changed: Vec<String> = body
        .iter()
        .filter(|l| l.starts_with(['-', '+']))
        .take(DIFF_LINES)
        .map(|l| format!("{} {}", &l[..1], collapse_js_whitespace(&l[1..])))
        .collect();
    if changed.is_empty() {
        return None;
    }
    let label = if labelled {
        format!(" ({})", legend.join(", "))
    } else {
        String::new()
    };
    Some(format!("diff{label}: {}", changed.join(" | ")))
}

fn with_diff(summary: &str, diff: Option<&str>) -> String {
    let Some(diff) = diff else {
        return cap(summary, SUMMARY_MAX_CHARS);
    };
    let room = SUMMARY_MAX_CHARS - 2;
    let shown = cap(diff, room - utf16_len(summary).min(LINE_MIN_CHARS));
    format!("{}; {shown}", cap(summary, room - utf16_len(&shown)))
}

/// A `failure_texts` row: the id and the text it hashes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailureText {
    pub id: String,
    pub summary: Option<String>,
    /// `JSON.stringify(errors)`, each error in its own key order.
    pub errors: String,
}

/// The stored failure text and its id, `None` with no summary and no error:
/// the id is sha256 of `JSON.stringify([summary, JSON.stringify(errors)])`.
pub fn failure_text(summary: Option<&str>, errors: &[Value]) -> Option<FailureText> {
    if summary.is_none() && errors.is_empty() {
        return None;
    }
    let text = stringify(&Value::Array(errors.to_vec()));
    let id = sha256_text(&stringify(&json!([summary, text])));
    Some(FailureText {
        id,
        summary: summary.map(str::to_owned),
        errors: text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_counts_utf16_units() {
        assert_eq!(cap("abcdef", 6), "abcdef");
        assert_eq!(cap("abcdef", 5), "ab...");
        assert_eq!(cap("\u{1F600}\u{1F600}xy", 5), "\u{1F600}...");
        // A cut inside a surrogate pair: JavaScript keeps a lone surrogate, UTF-8 has U+FFFD.
        assert_eq!(cap("x\u{1F600}yzw", 5), "x\u{FFFD}...");
        // `slice(0, -1)` below three.
        assert_eq!(cap("abcdef", 2), "abcde...");
    }

    #[test]
    fn diff_lines_after_a_legend() {
        let diff = "- Expected\r\n+ Received\n\n  {\n-   \"a\":   1,\n+   \"a\": 2,\n  }";
        assert_eq!(
            diff_text(diff).unwrap(),
            "diff (- Expected, + Received): - \"a\": 1, | + \"a\": 2,"
        );
        assert_eq!(diff_text("  same\n"), None);
    }
}
