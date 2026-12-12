//! Strict readers of a golden line's input (review wave-3b B1): a container is checked before a
//! field is read from it, a required field must be present (`null` only where the contract
//! allows it), and every failure names the field's path. `Value` indexing, which reads a
//! missing field as `null`, is not used on input.

use squeal_json::{Object, Value};

use crate::common::number_at;

pub fn object<'v>(v: &'v Value, at: &str) -> &'v Object {
    v.as_object()
        .unwrap_or_else(|| panic!("{at}: not an object: {v:?}"))
}

/// `v.key`, which must be present; `v` must be an object.
pub fn field<'v>(v: &'v Value, key: &str, at: &str) -> &'v Value {
    object(v, at)
        .get(key)
        .unwrap_or_else(|| panic!("{at}.{key}: missing"))
}

/// `v.key` where the contract lets it be absent; `v` must still be an object.
pub fn optional<'v>(v: &'v Value, key: &str, at: &str) -> Option<&'v Value> {
    object(v, at).get(key)
}

/// `v.key`, present, `None` for `null`.
pub fn nullable<'v>(v: &'v Value, key: &str, at: &str) -> Option<&'v Value> {
    let item = field(v, key, at);
    (!item.is_null()).then_some(item)
}

pub fn list<'v>(v: &'v Value, at: &str) -> &'v [Value] {
    v.as_array()
        .unwrap_or_else(|| panic!("{at}: not a list: {v:?}"))
}

pub fn text(v: &Value, at: &str) -> String {
    match v {
        Value::String(s) => s
            .as_str()
            .unwrap_or_else(|| panic!("{at}: text with a lone surrogate: {s:?}"))
            .to_owned(),
        other => panic!("{at}: not text: {other:?}"),
    }
}

pub fn boolean(v: &Value, at: &str) -> bool {
    v.as_bool()
        .unwrap_or_else(|| panic!("{at}: not a boolean: {v:?}"))
}

pub fn number(v: &Value, at: &str) -> f64 {
    number_at(v, at)
}

/// `v.key` as a number.
pub fn number_field(v: &Value, key: &str, at: &str) -> f64 {
    number_at(field(v, key, at), &format!("{at}.{key}"))
}

/// A list of text.
pub fn texts(v: &Value, at: &str) -> Vec<String> {
    list(v, at)
        .iter()
        .enumerate()
        .map(|(i, s)| text(s, &format!("{at}[{i}]")))
        .collect()
}

/// A list of numbers.
pub fn numbers(v: &Value, at: &str) -> Vec<f64> {
    list(v, at)
        .iter()
        .enumerate()
        .map(|(i, n)| number_at(n, &format!("{at}[{i}]")))
        .collect()
}
