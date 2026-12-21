//! `JSON.stringify(JSON.parse(text))` of one value of valid text, for a problem that quotes a
//! value. A loop with its own stack instead of recursion, so any depth is said. A container's
//! members are [`Cursor::members`]: first place, last value, array indices first. Scalars and
//! names print through `squeal_json`, so numbers and strings print exactly as before.

use squeal_json::{JsString, Value};

use super::cursor::{Cursor, Kind};

/// An open container: its close, its children (named in an object) and the next one to say.
type Open = (char, Vec<(Option<JsString>, usize)>, usize);

/// The text of the value at `at` in `source`.
pub(super) fn stringify(source: &str, at: usize) -> String {
    let cursor = Cursor::new(source);
    if cursor.kind(at) == Kind::Scalar {
        return squeal_json::to_string(&cursor.scalar(at));
    }
    let cursor = Cursor::with_ends(source, at);
    let mut out = String::new();
    let mut open: Vec<Open> = Vec::new();
    let mut next = Some(at);
    loop {
        if let Some(value) = next.take() {
            match cursor.kind(value) {
                Kind::Scalar => write_scalar(&mut out, &cursor.scalar(value)),
                Kind::Array => {
                    out.push('[');
                    let items = cursor.items(value).into_iter().map(|v| (None, v));
                    open.push((']', items.collect(), 0));
                }
                Kind::Object => {
                    out.push('{');
                    let members = cursor.members(value).into_iter();
                    open.push(('}', members.map(|(k, v)| (Some(k), v)).collect(), 0));
                }
            }
        }
        let Some((close, children, i)) = open.last_mut() else {
            return out;
        };
        let Some((name, value)) = children.get_mut(*i) else {
            out.push(*close);
            open.pop();
            continue;
        };
        if *i > 0 {
            out.push(',');
        }
        *i += 1;
        if let Some(name) = name.take() {
            out.push_str(&squeal_json::quote_js(&name));
            out.push(':');
        }
        next = Some(*value);
    }
}

fn write_scalar(out: &mut String, value: &Value) {
    out.push_str(&squeal_json::to_string(value));
}
