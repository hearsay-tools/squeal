//! JavaScript's `String(value)` and `===` on the values the imports read.

use rusqlite::types::ValueRef;
use squeal_json::Value;

/// `String(value)` of a SQLite column as `node:sqlite` returns it.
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

/// `String(value)` of a parsed JSON value (`${value}` in a template).
pub fn string_of(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => n.to_string(),
        Value::Real(x) => squeal_json::number(*x),
        Value::String(s) => s.to_string_lossy().into_owned(),
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                other => string_of(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".to_owned(),
    }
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
