//! A failed check's fingerprint and summary (`state/fingerprint.ts`,
//! `describeFailure`; spec 001 D6) and the id its text is stored under
//! (`store/repos/results.ts`, `storeFailureText`; spec 001 D8).

use crate::digest::sha256_text;
use crate::js::{collapse_js_whitespace, is_js_whitespace, js_trim};
use crate::volatile::{TempRoots, VtPattern, pattern_text, restore, stripped_view};
use squeal_json::{JsString, Value, array, to_string};

/// Longest summary, in UTF-16 code units.
pub const SUMMARY_MAX_CHARS: usize = 300;
/// Room the first line keeps beside a diff or causes.
const LINE_MIN_CHARS: usize = 120;
/// Changed lines of a diff a summary keeps.
const DIFF_LINES: usize = 8;

mod projection;
pub use projection::{Cause, CheckError, Phase, SourceLocation};

/// A failure's fingerprint and its concise summary.
///
/// The summary is a JavaScript string: its caps count and cut UTF-16 code units, so a cut
/// inside a surrogate pair keeps the lone half, which `JSON.stringify` then writes as `\ud83d`
/// (review wave 1 B3). It becomes UTF-8, the half as U+FFFD, only where Node encodes it: bound
/// as SQLite TEXT. The fingerprint is never cut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Described {
    pub fingerprint: JsString,
    pub summary: JsString,
}

/// A new runner result (spec 032 D14). Always apply Node 26's VT rules, regardless
/// of the host's version. Pass the same ordered `errors` to [`failure_text`].
pub fn describe_runner_failure(
    roots: &TempRoots,
    errors: &[Value],
    fallback: Option<&SourceLocation>,
) -> Described {
    let projected: Vec<_> = errors.iter().map(CheckError::from).collect();
    describe_failure(roots, VtPattern::Node24_21, &projected, fallback)
}

/// Fingerprint and summary of a failed check: the first non-empty line of the
/// first error's message, normalized, with its location, else `fallback`.
/// `roots` masks temp paths (`TempRoots::new`); `vt` is the Node whose terminal-control
/// pattern strips the message and diff (review wave 1 B4).
pub fn describe_failure(
    roots: &TempRoots,
    vt: VtPattern,
    errors: &[CheckError],
    fallback: Option<&SourceLocation>,
) -> Described {
    let Some(first) = errors.first() else {
        return Described {
            fingerprint: joined(&"fail @ ".into(), &place(fallback)),
            summary: "failed without an error message".into(),
        };
    };
    let line = first_line(&first.message, vt);
    let location = first.location.as_ref().or(fallback);
    let prefix = match first.phase.unwrap_or(Phase::Load) {
        Phase::Load => "",
        Phase::AfterTests => "error after its tests ran: ",
        Phase::Setup => "setup failed: ",
    };
    let opening = if line.is_empty() { &first.name } else { &line };
    let text = joined(&prefix.into(), &with_code(opening, first.code.as_ref()));
    let mut summary = with_causes(&text, &first.causes);
    match errors.len() - 1 {
        0 => {}
        1 => summary.push_str(" (1 more error)"),
        n => summary.push_str(&format!(" ({n} more errors)")),
    }
    let recorder = errors.iter().find_map(|e| e.recorder.as_ref());
    let diff = first.diff.as_ref().and_then(|d| diff_text(d, vt));
    let mut fingerprint = first.name.clone();
    fingerprint.push_str(": ");
    fingerprint.push_js(&roots.normalize(&line));
    fingerprint.push_str(" @ ");
    fingerprint.push_js(&place(location));
    Described {
        fingerprint,
        summary: with_recorder(&with_diff(&summary, diff.as_ref()), recorder),
    }
}

fn place(location: Option<&SourceLocation>) -> JsString {
    let Some(l) = location else { return "?".into() };
    let mut place = l.path.clone();
    place.push_str(&format!(":{}:{}", l.line, l.column));
    place
}

/// Lines as `split(/\r?\n/)` gives them.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l))
}

fn first_line(text: &JsString, vt: VtPattern) -> JsString {
    let view = stripped_view(text, vt);
    let line = lines(&view).find(|l| !js_trim(l).is_empty()).unwrap_or("");
    restore(collapse_js_whitespace(line))
}

/// `text` cut to at most `max` UTF-16 code units, ending in `...` when cut (`cap`). A cut
/// inside a surrogate pair keeps the lone half, as `slice` does.
pub fn cap(text: &JsString, max: usize) -> JsString {
    let length = text.len_utf16();
    if length <= max {
        return text.clone();
    }
    // `slice(0, max - 3)`: a negative end counts from the end.
    let end = if max >= 3 {
        max - 3
    } else {
        length.saturating_sub(3 - max)
    };
    let mut out = text.slice(0, end);
    out.push_str("...");
    out
}

/// `head + tail`.
fn joined(head: &JsString, tail: &JsString) -> JsString {
    let mut out = head.clone();
    out.push_js(tail);
    out
}

/// `text (CODE)`, unless the text already names the code.
pub fn with_code(text: &JsString, code: Option<&JsString>) -> JsString {
    let mut out = text.clone();
    if let Some(code) = code
        && !pattern_text(text).contains(pattern_text(code).as_ref())
    {
        out.push_str(" (");
        out.push_js(code);
        out.push_str(")");
    }
    out
}

/// One link of a cause chain as Squeal prints it.
pub fn cause_text(cause: &Cause) -> JsString {
    let message = if cause.message.is_empty() {
        cause.code.as_ref().unwrap_or(&cause.message)
    } else {
        &cause.message
    };
    with_code(message, cause.code.as_ref())
}

fn with_causes(text: &JsString, causes: &[Cause]) -> JsString {
    if causes.is_empty() {
        return text.clone();
    }
    let mut chain = JsString::new();
    for cause in causes {
        chain.push_str("; cause: ");
        chain.push_js(&cause_text(cause));
    }
    let shown = cap(
        &chain,
        SUMMARY_MAX_CHARS - text.len_utf16().min(LINE_MIN_CHARS),
    );
    joined(&cap(text, SUMMARY_MAX_CHARS - shown.len_utf16()), &shown)
}

fn with_recorder(summary: &JsString, recorder: Option<&JsString>) -> JsString {
    let Some(recorder) = recorder else {
        return summary.clone();
    };
    let note = joined(
        &"; ran under Squeal's recorder in NODE_OPTIONS: ".into(),
        recorder,
    );
    let note = cap(&note, SUMMARY_MAX_CHARS / 2);
    joined(&cap(summary, SUMMARY_MAX_CHARS - note.len_utf16()), &note)
}

/// `- X` or `+ X`: a sign, a space, then no whitespace (`/^- \S/`).
fn legend_line(line: &str, sign: char) -> bool {
    let mut chars = line.chars();
    chars.next() == Some(sign)
        && chars.next() == Some(' ')
        && chars.next().is_some_and(|c| !is_js_whitespace(c))
}

/// A diff's legend and first changed lines on one line; `None` with no changed line.
fn diff_text(diff: &JsString, vt: VtPattern) -> Option<JsString> {
    let view = stripped_view(diff, vt);
    let all: Vec<&str> = lines(&view).collect();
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
    Some(restore(format!("diff{label}: {}", changed.join(" | "))))
}

fn with_diff(summary: &JsString, diff: Option<&JsString>) -> JsString {
    let Some(diff) = diff else {
        return cap(summary, SUMMARY_MAX_CHARS);
    };
    let room = SUMMARY_MAX_CHARS - 2;
    let shown = cap(diff, room - summary.len_utf16().min(LINE_MIN_CHARS));
    let mut out = cap(summary, room - shown.len_utf16());
    out.push_str("; ");
    out.push_js(&shown);
    out
}

/// A `failure_texts` row: the id and the text it hashes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailureText {
    pub id: String,
    /// The summary as a JavaScript string; SQLite TEXT holds its lossy UTF-8.
    pub summary: Option<JsString>,
    /// `JSON.stringify(errors)`, each error in its own key order. Always well-formed: the
    /// writer escapes a lone surrogate.
    pub errors: String,
}

/// The stored failure text and its id, `None` with no summary and no error:
/// the id is sha256 of `JSON.stringify([summary, JSON.stringify(errors)])`. A lone surrogate
/// in the summary or an error is escaped in that text, so the id tells it from U+FFFD.
pub fn failure_text(summary: Option<&JsString>, errors: &[Value]) -> Option<FailureText> {
    if summary.is_none() && errors.is_empty() {
        return None;
    }
    let text = to_string(&Value::from(errors));
    let id = sha256_text(&to_string(&array![summary, &text]));
    Some(FailureText {
        id,
        summary: summary.cloned(),
        errors: text,
    })
}

#[cfg(test)]
#[path = "failure_tests.rs"]
mod tests;
