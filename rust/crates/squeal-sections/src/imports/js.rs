//! JavaScript's `String(value)` and `===` on the values the imports read.

use rusqlite::types::ValueRef;
use squeal_json::{JsString, Value};

/// `String(value)` of a SQLite column as `node:sqlite` returns it. SQLite TEXT is UTF-8 that
/// Node encoded (a lone surrogate already U+FFFD), so the text is a Rust `String`.
pub fn text_of(value: ValueRef<'_>) -> String {
    match value {
        ValueRef::Null => "null".to_owned(),
        ValueRef::Integer(n) => n.to_string(),
        #[allow(clippy::cast_precision_loss)]
        ValueRef::Real(x) => squeal_json::number(x),
        ValueRef::Text(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        // A `Uint8Array`'s `String` joins its bytes with commas.
        ValueRef::Blob(bytes) => bytes
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(","),
    }
}

/// `String(value)` of a parsed JSON value (`${value}` in a template), lone surrogates kept.
pub fn string_of(value: &Value) -> JsString {
    match value {
        Value::Null => JsString::from("null"),
        Value::Bool(b) => JsString::from(b.to_string()),
        Value::Int(n) => JsString::from(n.to_string()),
        Value::Real(x) => JsString::from(squeal_json::number(*x)),
        Value::String(s) => s.clone(),
        Value::Array(items) => {
            let mut out = JsString::new();
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(",");
                }
                if !item.is_null() {
                    out.push_js(&string_of(item));
                }
            }
            out
        }
        Value::Object(_) => JsString::from("[object Object]"),
    }
}

/// `a + b + ...` of JavaScript strings and Rust text.
pub fn concat<'a>(parts: impl IntoIterator<Item = Part<'a>>) -> JsString {
    let mut out = JsString::new();
    for part in parts {
        match part {
            Part::Text(text) => out.push_str(text),
            Part::Js(text) => out.push_js(text),
        }
    }
    out
}

/// One part of [`concat`].
pub enum Part<'a> {
    Text(&'a str),
    Js(&'a JsString),
}

/// JavaScript's `a === b` on two parsed values: primitives by value, an array or object never
/// equal to another parse's.
pub fn strict_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        #[allow(clippy::cast_precision_loss, clippy::float_cmp)]
        (Value::Int(x), Value::Real(y)) | (Value::Real(y), Value::Int(x)) => (*x as f64) == *y,
        #[allow(clippy::float_cmp)]
        (Value::Real(x), Value::Real(y)) => x == y,
        _ => false,
    }
}

/// A number's value, `None` for any other value.
pub fn number_of(value: &Value) -> Option<f64> {
    match value {
        #[allow(clippy::cast_precision_loss)]
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}
