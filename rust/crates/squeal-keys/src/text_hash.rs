//! Hashes of text that ignore its whitespace, by JavaScript's `\s`: a lint
//! finding's line (`lint/fingerprint.ts`) and a code body (`code/count/walk.ts`),
//! and the lint failure fingerprint.

use crate::digest::sha1_16;
use crate::js::{sort_utf16, strip_js_whitespace, utf16_slice};
use crate::json::stringify;
use fancy_regex::Regex;
use serde_json::json;
use std::sync::LazyLock;

/// A line's hash with its whitespace removed, so a reindent keeps it (spec 017 D2).
pub fn line_hash(line: &str) -> String {
    sha1_16(&strip_js_whitespace(line))
}

/// A code body's hash (spec 021 D2): `text.slice(from, to)`, offsets in UTF-16
/// code units, with its whitespace removed.
pub fn body_hash(text: &str, from: usize, to: usize) -> String {
    sha1_16(&strip_js_whitespace(&utf16_slice(text, from, to)))
}

/// The rules whose message template names a line of the file, and that part of the template.
static LINE_TEMPLATES: LazyLock<[(&str, Regex); 1]> = LazyLock::new(|| {
    [(
        "react-hooks/exhaustive-deps",
        // `\d` is ASCII in JavaScript without the `u` flag.
        Regex::new(r"( Hook \(at line )[0-9]+(\) change on every render)").expect("valid template"),
    )]
});

/// The message a finding is compared by: a listed rule's first template match
/// has its line replaced by `N` (row 017-22); every other message as it is.
pub fn finding_message(rule: Option<&str>, message: &str) -> String {
    let template = rule.and_then(|r| LINE_TEMPLATES.iter().find(|(name, _)| *name == r));
    match template {
        Some((_, pattern)) => pattern.replacen(message, 1, "${1}N${2}").into_owned(),
        None => message.to_owned(),
    }
}

/// A lint finding as its fingerprint reads it: no line, no column.
#[derive(Clone, Copy, Debug)]
pub struct Finding<'a> {
    pub rule: Option<&'a str>,
    pub message: &'a str,
}

/// The failure fingerprint of a file's findings (spec 017 D2): the sorted
/// multiset of `JSON.stringify([rule, message])`, hashed; `None` with no finding.
pub fn lint_fingerprint(findings: &[Finding<'_>]) -> Option<String> {
    if findings.is_empty() {
        return None;
    }
    let mut pairs: Vec<String> = findings
        .iter()
        .map(|f| stringify(&json!([f.rule, finding_message(f.rule, f.message)])))
        .collect();
    sort_utf16(&mut pairs);
    Some(sha1_16(&format!("[{}]", pairs.join(","))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hook_template_line_reads_n_once() {
        let rule = Some("react-hooks/exhaustive-deps");
        let message =
            "x Hook (at line 136) change on every render. Hook (at line 2) change on every render";
        assert_eq!(
            finding_message(rule, message),
            "x Hook (at line N) change on every render. Hook (at line 2) change on every render"
        );
        assert_eq!(finding_message(Some("no-var"), message), message);
        assert_eq!(finding_message(None, message), message);
    }

    #[test]
    fn whitespace_by_javascript() {
        assert_eq!(line_hash("\u{FEFF}a b"), line_hash("ab"));
        assert_ne!(line_hash("a\u{85}b"), line_hash("ab"));
        assert_eq!(body_hash("x\u{1F600} f()", 3, 99), line_hash("f()"));
    }
}
