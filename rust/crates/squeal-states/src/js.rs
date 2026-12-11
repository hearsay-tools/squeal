//! JavaScript's reading of the JSON rows a daemon publishes: `typeof` checks, `Object.entries`,
//! number comparisons and template text, as the TypeScript readers that `outstanding` calls use
//! them.

use squeal_json::{JsString, Object, Value};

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
        // Keys are read by well-formed names: a key with a lone surrogate never equals one, so it
        // is left out rather than read as U+FFFD, which could.
        Some(Value::Object(o)) => o
            .iter()
            .filter_map(|(k, v)| Some((k.as_str()?.to_owned(), v)))
            .collect(),
        Some(Value::Array(items)) => items
            .iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v))
            .collect(),
        _ => Vec::new(),
    }
}

/// `Object.values(value)` of an object or an array: every value, whatever its key (review
/// wave-2b-r2 N2); none for anything else.
pub fn values_of(value: Option<&Value>) -> Vec<&Value> {
    match value {
        Some(Value::Object(o)) => o.iter().map(|(_, v)| v).collect(),
        Some(Value::Array(items)) => items.iter().collect(),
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
pub fn text(value: Option<&Value>) -> JsString {
    match value {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::Bool(b)) => b.to_string().as_str().into(),
        Some(Value::Int(n)) => n.to_string().as_str().into(),
        Some(Value::Real(x)) => squeal_json::number(*x).as_str().into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(items)) => {
            let parts: Vec<JsString> = items
                .iter()
                .map(|v| match v {
                    Value::Null => JsString::new(),
                    v => text(Some(v)),
                })
                .collect();
            join(&parts, ",")
        }
        Some(Value::Object(_)) => "[object Object]".into(),
    }
}

/// `parts.join(separator)`, as JavaScript joins strings.
pub fn join(parts: &[JsString], separator: &str) -> JsString {
    let mut out = JsString::new();
    for (at, part) in parts.iter().enumerate() {
        if at > 0 {
            out.push_str(separator);
        }
        out.push_js(part);
    }
    out
}

/// `${before}${text}${after}`.
pub fn around(before: &str, text: &JsString, after: &str) -> JsString {
    let mut out = JsString::from(before);
    out.push_js(text);
    out.push_str(after);
    out
}

/// `value.kind`, as text; `""` when it has none.
pub fn kind(standing: &Object) -> &str {
    standing.get("kind").and_then(Value::as_str).unwrap_or("")
}
