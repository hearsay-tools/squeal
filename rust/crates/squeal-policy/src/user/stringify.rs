//! `JSON.stringify(JSON.parse(text))` of one value of valid text, for a problem that quotes a
//! value. A loop with its own stack instead of recursion, so any depth is said. An array level,
//! or an object whose members print as written ([`Cursor::in_order`]), is one 8-byte entry: its
//! next item or member is found in the text. Another object keeps its members
//! ([`Cursor::members`]: first place, last value, array indices first), the order they print in.
//! Scalars and names print through `squeal_json`, so numbers and strings print exactly as
//! before.

use squeal_json::JsString;

use super::cursor::{Cursor, Kind};

/// One open container.
enum Level {
    /// An array and the offset of its next item, [`DONE`] after the last.
    Array(u32),
    /// An object printed as written and the offset of its next member's name, or [`DONE`].
    Fields(u32),
    /// An object: its members and the next one are the top of the objects' stack.
    Object,
}

const DONE: u32 = u32::MAX;

/// The text of the value at `at`.
pub(super) fn stringify(cursor: &Cursor<'_>, at: usize) -> String {
    if cursor.kind(at) == Kind::Scalar {
        return squeal_json::to_string(&cursor.scalar(at));
    }
    let cursor = cursor.with_ends(at);
    let mut out = String::new();
    let mut levels: Vec<Level> = Vec::new();
    let mut objects: Vec<(Vec<(JsString, usize)>, usize)> = Vec::new();
    let mut next = Some(at);
    loop {
        if let Some(value) = next.take() {
            match cursor.kind(value) {
                Kind::Scalar => out.push_str(&squeal_json::to_string(&cursor.scalar(value))),
                Kind::Array => {
                    out.push('[');
                    let first = cursor.first(value);
                    levels.push(Level::Array(first.map_or(DONE, |i| i as u32)));
                }
                Kind::Object if cursor.in_order(value) => {
                    out.push('{');
                    let first = cursor.first(value);
                    levels.push(Level::Fields(first.map_or(DONE, |i| i as u32)));
                }
                Kind::Object => {
                    out.push('{');
                    objects.push((cursor.members(value), 0));
                    levels.push(Level::Object);
                }
            }
        }
        match levels.last_mut() {
            None => return out,
            Some(Level::Array(DONE)) => {
                out.push(']');
                levels.pop();
            }
            Some(Level::Fields(DONE)) => {
                out.push('}');
                levels.pop();
            }
            Some(Level::Fields(field)) => {
                if !out.ends_with('{') {
                    out.push(',');
                }
                let (name, value) = cursor.member(*field as usize);
                *field = cursor.after(value).map_or(DONE, |i| i as u32);
                out.push_str(&squeal_json::quote_js(&name));
                out.push(':');
                next = Some(value);
            }
            Some(Level::Array(item)) => {
                // Only an array that has said no item yet ends its text with `[`.
                if !out.ends_with('[') {
                    out.push(',');
                }
                let at = *item as usize;
                *item = cursor.after(at).map_or(DONE, |i| i as u32);
                next = Some(at);
            }
            Some(Level::Object) => {
                let Some((members, i)) = objects.last_mut() else {
                    return out;
                };
                let Some((name, value)) = members.get_mut(*i) else {
                    out.push('}');
                    objects.pop();
                    levels.pop();
                    continue;
                };
                if *i > 0 {
                    out.push(',');
                }
                *i += 1;
                out.push_str(&squeal_json::quote_js(&std::mem::take(name)));
                out.push(':');
                next = Some(*value);
            }
        }
    }
}
