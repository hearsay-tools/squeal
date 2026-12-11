//! JavaScript's reading of the JSON rows a daemon publishes: `typeof` checks, `Object.entries`,
//! number comparisons and template text, as the TypeScript readers that `outstanding` calls use
//! them.

use squeal_json::{Object, Value};

/// `typeof value === "number"`: the number, as a double.
pub fn num(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

/// `typeof value === "number"` of a property that may be absent.
pub fn is_num(value: Option<&Value>) -> bool {
    value.and_then(num).is_some()
}

/// `typeof value === "string"` of a property that may be absent.
pub fn is_text(value: Option<&Value>) -> bool {
    value.and_then(Value::as_js_str).is_some()
}

/// `typeof value === "object" && value !== null`: an object or an array.
pub fn is_object(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Object(_) | Value::Array(_)))
}

/// `Object.entries(value)` of an object or an array (`entriesOf`); none for anything else.
pub fn entries_of(value: Option<&Value>) -> Vec<(String, &Value)> {
    match value {
        Some(Value::Object(o)) => o
            .iter()
            .map(|(k, v)| (k.to_string_lossy().into_owned(), v))
            .collect(),
        Some(Value::Array(items)) => items
            .iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v))
            .collect(),
        _ => Vec::new(),
    }
}

/// `a < b` of two values JavaScript compares as numbers; `false` when either is not one.
pub fn less(a: &Value, b: &Value) -> bool {
    matches!((num(a), num(b)), (Some(a), Some(b)) if a < b)
}

/// `Math.max(0, now - at)`: an integer while `at` is one.
pub fn age(now: i64, at: &Value) -> Value {
    match at {
        Value::Int(n) => Value::Int((now - n).max(0)),
        other => {
            let x = now as f64 - num(other).unwrap_or(f64::NAN);
            // `Math.max(0, NaN)` is `NaN`.
            Value::Real(if x.is_nan() { x } else { x.max(0.0) })
        }
    }
}

/// `${value}`: a template's text of a JSON value, `undefined` for an absent one.
pub fn text(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(Value::Null) => "null".to_owned(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Int(n)) => n.to_string(),
        Some(Value::Real(x)) => squeal_json::number(*x),
        Some(Value::String(s)) => s.to_string_lossy().into_owned(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| match v {
                Value::Null => String::new(),
                v => text(Some(v)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".to_owned(),
    }
}

/// `value.kind`, as text; `""` when it has none.
pub fn kind(standing: &Object) -> &str {
    standing.get("kind").and_then(Value::as_str).unwrap_or("")
}
