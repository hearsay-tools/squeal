//! `JSON.stringify(value)` and `JSON.stringify(value, null, 2)` (ECMA-262 25.5.2).

use std::fmt::Write as _;

use crate::{JsString, MAX_SAFE_INTEGER, Value, number};

/// `JSON.stringify(value)`: no whitespace.
pub fn to_string(value: &Value) -> String {
    let mut out = String::new();
    write_value(&mut out, value, None, 0);
    out
}

/// `JSON.stringify(value, null, 2)`: two spaces per level; an empty array or object stays `[]`
/// or `{}`, and a key is followed by `": "`.
pub fn to_string_pretty(value: &Value) -> String {
    let mut out = String::new();
    write_value(&mut out, value, Some("  "), 0);
    out
}

/// `text` as a JSON string literal, escaped as `JSON.stringify` does (`QuoteJSONString`): `"`
/// and `\`, the short escapes `\b \t \n \f \r`, other code points below U+0020 as `\u00xx` in
/// lowercase hex, and everything else (`é`, U+2028, U+007F, `</`) as itself.
pub fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    write_quoted(&mut out, text.chars().map(Ok));
    out
}

/// [`quote`] for a JavaScript string: a lone surrogate is written `\ud800`, lowercase, as
/// `JSON.stringify` writes it (ES2019 well-formed `JSON.stringify`). The text is always
/// well-formed UTF-8.
pub fn quote_js(text: &JsString) -> String {
    let mut out = String::with_capacity(text.len_utf16() + 2);
    write_js(&mut out, text);
    out
}

fn write_js(out: &mut String, text: &JsString) {
    match text.as_str() {
        Some(text) => write_quoted(out, text.chars().map(Ok)),
        None => write_quoted(out, text.code_points()),
    }
}

/// `JSON.stringify(value)`, for messages.
impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&to_string(self))
    }
}

fn write_value(out: &mut String, value: &Value, indent: Option<&str>, depth: usize) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Int(n) if (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(n) => {
            write!(out, "{n}").expect("writing to a String cannot fail");
        }
        // Review N3: an integer JavaScript cannot hold exactly is written as the double it
        // would hold, through `Number::toString`.
        #[allow(clippy::cast_precision_loss)]
        Value::Int(n) => out.push_str(&number(*n as f64)),
        Value::Real(x) if x.is_finite() => out.push_str(&number(*x)),
        Value::Real(_) => out.push_str("null"),
        Value::String(text) => write_js(out, text),
        Value::Array(items) => {
            write_list(out, '[', ']', items.iter(), indent, depth, |out, item| {
                write_value(out, item, indent, depth + 1);
            });
        }
        Value::Object(object) => {
            write_list(
                out,
                '{',
                '}',
                object.iter(),
                indent,
                depth,
                |out, (key, item)| {
                    write_js(out, key);
                    out.push(':');
                    if indent.is_some() {
                        out.push(' ');
                    }
                    write_value(out, item, indent, depth + 1);
                },
            );
        }
    }
}

fn write_list<T>(
    out: &mut String,
    open: char,
    close: char,
    items: impl ExactSizeIterator<Item = T>,
    indent: Option<&str>,
    depth: usize,
    mut write_item: impl FnMut(&mut String, T),
) {
    out.push(open);
    if items.len() == 0 {
        out.push(close);
        return;
    }
    for (i, item) in items.enumerate() {
        if i > 0 {
            out.push(',');
        }
        if let Some(step) = indent {
            out.push('\n');
            out.push_str(&step.repeat(depth + 1));
        }
        write_item(out, item);
    }
    if let Some(step) = indent {
        out.push('\n');
        out.push_str(&step.repeat(depth));
    }
    out.push(close);
}

fn write_quoted(out: &mut String, points: impl Iterator<Item = Result<char, u16>>) {
    out.push('"');
    for point in points {
        let c = match point {
            Ok(c) => c,
            Err(unit) => {
                write!(out, "\\u{unit:04x}").expect("writing to a String");
                continue;
            }
        };
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c < ' ' => write!(out, "\\u{:04x}", c as u32).expect("writing to a String"),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::{quote, quote_js, to_string, to_string_pretty};
    use crate::{JsString, Object, Value};

    #[test]
    fn pretty_matches_the_probe() {
        // Node 26.13: JSON.stringify({ schemaVersion: 1, b: [], a: {}, s: "é\u0001 </",
        // n: null }, null, 2), from `research/probes/wire-and-cli-contracts/json-numbers/`.
        let mut object = Object::new();
        object.insert("schemaVersion", Value::Int(1));
        object.insert("b", Value::Array(vec![]));
        object.insert("a", Object::new());
        object.insert("s", "é\u{1}\u{2028}</");
        object.insert("n", Value::Null);
        assert_eq!(
            to_string_pretty(&Value::Object(object)),
            concat!(
                "{\n  \"schemaVersion\": 1,\n  \"b\": [],\n  \"a\": {},\n",
                "  \"s\": \"é\\u0001\u{2028}</\",\n  \"n\": null\n}",
            )
        );
    }

    #[test]
    fn nests_with_two_spaces_per_level() {
        let mut inner = Object::new();
        inner.insert(
            "list",
            Value::Array(vec![Value::Int(1), Value::Real(2.5), Value::Null]),
        );
        let value = Value::Array(vec![Value::Object(inner), Value::Bool(true)]);
        assert_eq!(
            to_string_pretty(&value),
            "[\n  {\n    \"list\": [\n      1,\n      2.5,\n      null\n    ]\n  },\n  true\n]"
        );
        assert_eq!(to_string(&value), r#"[{"list":[1,2.5,null]},true]"#);
    }

    #[test]
    fn keeps_integers_apart_from_reals() {
        let value = Value::Array(vec![
            Value::Int(1797000653556),
            Value::Real(3.0),
            Value::Real(-0.0),
            Value::Real(f64::NAN),
            Value::Real(f64::INFINITY),
            Value::Int(-42),
        ]);
        assert_eq!(to_string(&value), "[1797000653556,3,0,null,null,-42]");
    }

    #[test]
    fn an_unsafe_integer_is_written_as_javascript_holds_it() {
        // Node 26.13: JSON.stringify(9007199254740993) and JSON.stringify(-(2 ** 63)).
        let value = Value::Array(vec![
            Value::Int(9007199254740991),
            Value::Int(9007199254740993),
            Value::Int(i64::MIN),
            Value::from(i64::MAX),
        ]);
        assert_eq!(
            to_string(&value),
            "[9007199254740991,9007199254740992,-9223372036854776000,9223372036854776000]"
        );
        assert_eq!(
            Value::from(9007199254740993),
            Value::Real(9007199254740992.0)
        );
        assert_eq!(
            Value::from(-9007199254740991),
            Value::Int(-9007199254740991)
        );
    }

    #[test]
    fn escapes_as_json_stringify() {
        // Node 26.13: JSON.stringify("\u0000\b\t\n\f\r\u001f\u007f\"\\/ ").
        assert_eq!(
            quote("\u{0}\u{8}\t\n\u{c}\r\u{1f}\u{7f}\"\\/\u{2028}"),
            "\"\\u0000\\b\\t\\n\\f\\r\\u001f\u{7f}\\\"\\\\/\u{2028}\""
        );
    }

    #[test]
    fn writes_a_lone_surrogate_as_a_lowercase_escape() {
        // Node 26.13 and 22.19: JSON.stringify({"\uD800": ["\uDC00x", "\u{1F600}".slice(0, 1)]}).
        let mut object = Object::new();
        object.insert(
            JsString::from_utf16(vec![0xD800]),
            Value::Array(vec![
                Value::String(JsString::from_utf16(vec![0xDC00, 0x78])),
                Value::String(JsString::from("\u{1F600}").slice(0, 1)),
            ]),
        );
        assert_eq!(
            to_string(&Value::Object(object)),
            r#"{"\ud800":["\udc00x","\ud83d"]}"#
        );
        assert_eq!(quote_js(&JsString::from("a\u{1F600}")), "\"a\u{1F600}\"");
    }
}
