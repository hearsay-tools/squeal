//! `src/core/text.ts`: the words every status text shares.

use squeal_json::{JsString, quote_js};

use crate::js;
use crate::js::{js_floor, js_max, js_round, num};
use crate::views::TestFileRef;

/// `plural(count, word)`: `1 check`, `2 checks`, `0 checks`.
pub fn plural(count: f64, word: &str) -> String {
    format!(
        "{} {word}{}",
        num(count),
        if count == 1.0 { "" } else { "s" }
    )
}

/// `testFileText(ref)`: the project, when there is one, leads the path.
pub fn test_file_text(file: &TestFileRef) -> JsString {
    if file.project.is_empty() {
        file.path.clone()
    } else {
        js![file.project, ": ", file.path]
    }
}

/// The end `slice(0, end)` keeps of `len` items: ECMA-262's `ToIntegerOrInfinity` (`NaN` is 0,
/// a fraction truncates toward zero), then a negative end counts from the end, both clamped to
/// `0..=len` (review Wave 3 N2).
pub fn slice_end(len: usize, end: f64) -> usize {
    let end = if end.is_nan() { 0.0 } else { end.trunc() };
    let len_f = len as f64;
    let at = if end < 0.0 {
        (len_f + end).max(0.0)
    } else {
        end.min(len_f)
    };
    // `at` is a whole number in `0..=len`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = at as usize;
    at
}

/// `cap(text, max)`: at most `max` code units, ending in `...` when cut. `max` is any number, as
/// in TypeScript: `text.length <= max` compares doubles (false for `NaN`), and the cut is
/// `slice(0, max - 3)` with `slice`'s coercion ([`slice_end`]), so below 3 a negative end counts
/// from the end and `NaN` keeps nothing.
pub fn cap(text: &JsString, max: f64) -> JsString {
    let len = text.len_utf16();
    if len as f64 <= max {
        return text.clone();
    }
    js![text.slice(0, slice_end(len, max - 3.0)), "..."]
}

/// `durationText(ms)`: `12 s`, `1 min 12 s`, `10 min`, whole seconds by `Math.round`.
pub fn duration_text(ms: f64) -> String {
    duration_text_by(ms, js_round)
}

/// `durationText(ms, round)`: whole seconds by `round` (`Math.floor` for a wait against a
/// bound, so it does not read as the bound before it is reached).
pub fn duration_text_by(ms: f64, round: fn(f64) -> f64) -> String {
    let seconds = js_max(0.0, round(ms / 1000.0));
    if seconds < 60.0 {
        return format!("{} s", num(seconds));
    }
    // `%` is the remainder with the dividend's sign, as Rust's.
    let rest = seconds % 60.0;
    let minutes = num(js_floor(seconds / 60.0));
    if rest == 0.0 {
        format!("{minutes} min")
    } else {
        format!("{minutes} min {} s", num(rest))
    }
}

/// `SAFE_WORD`, `/^[\w@%+=:,./-]+$/` without the `u` flag: ASCII word characters and those
/// signs, by code unit.
fn safe_word(word: &JsString) -> bool {
    !word.is_empty()
        && word.units().all(|u| {
            u < 0x80 && {
                let c = u as u8;
                c.is_ascii_alphanumeric() || b"_@%+=:,./-".contains(&c)
            }
        })
}

/// `shellWord(word)`: bare when the shell reads it whole, else single-quoted, `'` as `'\''`.
pub fn shell_word(word: &JsString) -> JsString {
    if safe_word(word) {
        return word.clone();
    }
    let quote: Vec<u16> = "'\\''".encode_utf16().collect();
    let mut units = vec![u16::from(b'\'')];
    for u in word.units() {
        if u == u16::from(b'\'') {
            units.extend(&quote);
        } else {
            units.push(u);
        }
    }
    units.push(u16::from(b'\''));
    JsString::from_utf16(units)
}

/// Shell quoting alone does not stop a filename from becoming a CLI flag.
pub fn path_word(path: &JsString) -> JsString {
    if path.units().next() == Some(u16::from(b'-')) {
        shell_word(&js!["./", path])
    } else {
        shell_word(path)
    }
}

/// `PATHS_NAMED`: the most paths a note or a reason names before "N more".
pub const PATHS_NAMED: f64 = 5.0;

/// `listPaths(paths, max)`: at most `max` paths, then `and N more`. `max` is any number:
/// `slice(0, max)` coerces it ([`slice_end`]), and the count is `paths.length - max` as a double.
pub fn list_paths(paths: &[JsString], max: f64) -> JsString {
    let shown = js::join(&paths[..slice_end(paths.len(), max)], ", ");
    if paths.len() as f64 > max {
        js![shown, " and ", num(paths.len() as f64 - max), " more"]
    } else {
        shown
    }
}

/// `JSON.stringify(text)` as a JavaScript string.
fn quoted(text: &JsString) -> JsString {
    quote_js(text).into()
}

/// `excludedProjectsText(entries)`'s two fields.
#[derive(Debug, Clone, PartialEq)]
pub struct ExcludedProjects {
    pub text: JsString,
    /// Whether the verb that follows is plural.
    pub plural: bool,
}

/// `quoted(list, join)`: `"a"`, `"a" and "b"`, `"a", "b" and "c"`.
fn quoted_list(list: &[&JsString], join: &str) -> JsString {
    let all: Vec<JsString> = list.iter().map(|e| quoted(e)).collect();
    match all.split_last() {
        None => "undefined".into(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => js![js::join(rest, ", "), " ", join, " ", last],
    }
}

/// `excludedProjectsText(entries)`: names as projects, patterns (a `*`) as selectors.
pub fn excluded_projects_text(entries: &[JsString]) -> ExcludedProjects {
    let star = |e: &JsString| e.units().any(|u| u == u16::from(b'*'));
    let names: Vec<&JsString> = entries.iter().filter(|e| !star(e)).collect();
    let patterns: Vec<&JsString> = entries.iter().filter(|e| star(e)).collect();
    let mut parts = Vec::new();
    if !names.is_empty() {
        let word = if names.len() == 1 {
            "project"
        } else {
            "projects"
        };
        parts.push(js![word, " ", quoted_list(&names, "and")]);
    }
    if !patterns.is_empty() {
        parts.push(js!["projects matching ", quoted_list(&patterns, "or")]);
    }
    ExcludedProjects {
        text: js::join(&parts, " and "),
        plural: !patterns.is_empty() || names.len() > 1,
    }
}

/// `EXCLUDED_GLOBS_NAMED`.
const EXCLUDED_GLOBS_NAMED: usize = 3;

/// `excludedFilesText(globs)`: `Vitest test files matching "a" or "b"`, past three `and N more
/// globs`. With no glob, TypeScript's `quoted.pop()` reads `undefined`, and so does this.
pub fn excluded_files_text(globs: &[JsString]) -> JsString {
    let quoted: Vec<JsString> = globs
        .iter()
        .take(EXCLUDED_GLOBS_NAMED)
        .map(quoted)
        .collect();
    let rest = globs.len() - quoted.len();
    if rest > 0 {
        let more = plural(rest as f64, "more glob");
        return js![
            "Vitest test files matching ",
            js::join(&quoted, ", "),
            " and ",
            more
        ];
    }
    let listed = match quoted.split_last() {
        None => "undefined".into(),
        Some((last, [])) => last.clone(),
        Some((last, others)) => js![js::join(others, ", "), " or ", last],
    };
    js!["Vitest test files matching ", listed]
}
