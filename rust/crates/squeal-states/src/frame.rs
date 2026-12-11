//! `testFileFrame` (`src/core/status/test-frame.ts`): the first frame of a failure's stack in
//! its check's own test file. The four patterns are ported by hand, each next to its source.

use squeal_json::Value;
use squeal_keys::js::is_js_whitespace;

use crate::model::{CheckId, Kind, Location};

struct Position {
    path: String,
    line: i64,
    column: Option<i64>,
}

/// A character JavaScript's `.` does not match.
fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn trim_end_js(text: &str) -> &str {
    text.trim_end_matches(is_js_whitespace)
}

fn digits(text: &str) -> Option<i64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// `(.+?)\s*$`: the rest without trailing whitespace, not empty, every character one `.` takes.
fn frame(rest: &str) -> Option<&str> {
    let kept = trim_end_js(rest);
    (!kept.is_empty() && !kept.contains(is_line_terminator)).then_some(kept)
}

/// `V8_FRAME`, `/^\s*at (?:async (?!\(.*\)\s*$))?(.+?)\s*$/`: the frame after `at `.
fn v8_frame(text: &str) -> Option<&str> {
    let rest = text
        .trim_start_matches(is_js_whitespace)
        .strip_prefix("at ")?;
    if let Some(after) = rest.strip_prefix("async ") {
        // `(?!\(.*\)\s*$)`: no `(…)` alone after `async `.
        let kept = trim_end_js(after);
        let alone = kept.len() >= 2
            && kept.starts_with('(')
            && kept.ends_with(')')
            && !kept[1..kept.len() - 1].contains(is_line_terminator);
        if !alone && let Some(found) = frame(after) {
            return Some(found);
        }
    }
    frame(rest)
}

/// `V8_POSITION`, `/^(.+):(\d+):(\d+)$/`.
fn v8_position_of(text: &str) -> Option<Position> {
    let (head, column) = text.rsplit_once(':')?;
    let (path, line) = head.rsplit_once(':')?;
    if path.is_empty() || path.contains(is_line_terminator) {
        return None;
    }
    Some(Position {
        path: path.to_owned(),
        line: digits(line)?,
        column: Some(digits(column)?),
    })
}

/// `v8Position`: inside the parentheses after the first ` (`, else the whole frame.
fn v8_position(frame: &str) -> Option<Position> {
    let place = match frame.find(" (") {
        Some(open) if frame.ends_with(')') && open + 2 <= frame.len() - 1 => {
            &frame[open + 2..frame.len() - 1]
        }
        // `slice(open + 2, -1)` of a frame whose `)` is the one of ` (`: empty.
        Some(_) if frame.ends_with(')') => "",
        _ => frame,
    };
    v8_position_of(place)
}

/// `PYTEST_ENTRY`, `/^(\S[^:]*):(\d+):(?: |$)/`.
fn pytest_entry(text: &str) -> Option<Position> {
    let (path, rest) = text.split_once(':')?;
    if path.chars().next().is_none_or(is_js_whitespace) {
        return None;
    }
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    let after = rest[end..].strip_prefix(':')?;
    if !(after.is_empty() || after.starts_with(' ')) {
        return None;
    }
    Some(Position {
        path: path.to_owned(),
        line: digits(&rest[..end])?,
        column: None,
    })
}

/// `NATIVE_ENTRY`, `/^\s*File "(.+)", line (\d+)/`: the last `", line <digit>` that `.+` reaches.
fn native_entry(text: &str) -> Option<Position> {
    let rest = text
        .trim_start_matches(is_js_whitespace)
        .strip_prefix("File \"")?;
    let reach = rest.find(is_line_terminator).unwrap_or(rest.len());
    const SEP: &str = "\", line ";
    let at = rest
        .match_indices(SEP)
        .map(|(at, _)| at)
        .filter(|&at| at >= 1 && at <= reach)
        .filter(|&at| rest[at + SEP.len()..].starts_with(|c: char| c.is_ascii_digit()))
        .last()?;
    let tail = &rest[at + SEP.len()..];
    let end = tail
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(tail.len());
    Some(Position {
        path: rest[..at].to_owned(),
        line: digits(&tail[..end])?,
        column: None,
    })
}

fn positions(stack: &str) -> Vec<Position> {
    stack
        .split('\n')
        .filter_map(|text| {
            v8_frame(text)
                .and_then(v8_position)
                .or_else(|| pytest_entry(text))
                .or_else(|| native_entry(text))
        })
        .collect()
}

/// `prefixOf`: what the stack's paths lack before a root-relative path, read from the position
/// that names `location`.
fn prefix_of<'l>(found: &[Position], location: &'l Location) -> Option<&'l str> {
    let named = found.iter().find(|p| {
        p.line == location.line
            && p.column.is_none_or(|c| c == location.column)
            && (p.path == location.path || location.path.ends_with(&format!("/{}", p.path)))
    })?;
    Some(&location.path[..location.path.len() - named.path.len()])
}

/// `testFileFrame(check, errors)`: `{ path, line, column? }`, or `None`.
pub fn test_file_frame(check: &CheckId, errors: &[Value]) -> Option<Value> {
    let first = errors.first()?;
    let location = first.get("location").and_then(Location::from_json)?;
    let stack = first.get("stack").and_then(Value::as_str)?;
    if check.kind == Kind::Setup || check.test_path.is_empty() || location.path == check.test_path {
        return None;
    }
    let found = positions(stack);
    let prefix = prefix_of(&found, &location)?;
    let frame = found
        .iter()
        .find(|p| format!("{prefix}{}", p.path) == check.test_path)?;
    let mut out = squeal_json::Object::new();
    out.insert("path", check.test_path.as_str());
    out.insert("line", frame.line);
    if let Some(column) = frame.column {
        out.insert("column", column);
    }
    Some(Value::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(text: &str) -> Option<(String, i64, Option<i64>)> {
        positions(text)
            .into_iter()
            .next()
            .map(|p| (p.path, p.line, p.column))
    }

    #[test]
    fn reads_each_frame_form() {
        let at = |p: &str, l, c| Some((p.to_owned(), l, c));
        assert_eq!(place("    at f (src/a.ts:3:4)"), at("src/a.ts", 3, Some(4)));
        assert_eq!(place("    at src/a.ts:3:4"), at("src/a.ts", 3, Some(4)));
        assert_eq!(
            place("    at async src/(g)/a.ts:3:4"),
            at("src/(g)/a.ts", 3, Some(4))
        );
        assert_eq!(
            place("    at async (src/a.ts:3:4)"),
            at("src/a.ts", 3, Some(4))
        );
        assert_eq!(place("tests/t.py:12: in f"), at("tests/t.py", 12, None));
        assert_eq!(place("tests/t.py:12:"), at("tests/t.py", 12, None));
        assert_eq!(place(" tests/t.py:12: in f"), None);
        assert_eq!(
            place(r#"  File "/r/t.py", line 9, in f"#),
            at("/r/t.py", 9, None)
        );
        assert_eq!(place("    at <anonymous>"), None);
    }
}
