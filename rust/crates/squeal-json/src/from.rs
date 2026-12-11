//! Rust values as [`Value`]s.

use crate::{JsString, MAX_SAFE_INTEGER, Object, Value};

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Value::Bool(value)
    }
}

/// A safe integer stays a [`Value::Int`]; a larger one is the double JavaScript would hold.
impl From<i64> for Value {
    fn from(value: i64) -> Self {
        if (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&value) {
            Value::Int(value)
        } else {
            // JavaScript holds the nearest double; this cast rounds to it.
            #[allow(clippy::cast_precision_loss)]
            Value::Real(value as f64)
        }
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Value::Real(value)
    }
}

impl From<JsString> for Value {
    fn from(value: JsString) -> Self {
        Value::String(value)
    }
}

impl From<&JsString> for Value {
    fn from(value: &JsString) -> Self {
        Value::String(value.clone())
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Value::String(value.into())
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Value::String(value.into())
    }
}

impl From<&String> for Value {
    fn from(value: &String) -> Self {
        Value::String(value.into())
    }
}

impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(value: Vec<T>) -> Self {
        Value::Array(value.into_iter().map(Into::into).collect())
    }
}

impl<T: Clone + Into<Value>> From<&[T]> for Value {
    fn from(value: &[T]) -> Self {
        Value::Array(value.iter().cloned().map(Into::into).collect())
    }
}

impl<T: Clone + Into<Value>> From<&Vec<T>> for Value {
    fn from(value: &Vec<T>) -> Self {
        Value::from(value.as_slice())
    }
}

/// A pair as a two-item array, as `JSON.stringify` writes a `[a, b]` tuple.
impl<A: Into<Value>, B: Into<Value>> From<(A, B)> for Value {
    fn from((a, b): (A, B)) -> Self {
        Value::Array(vec![a.into(), b.into()])
    }
}

impl From<Object> for Value {
    fn from(value: Object) -> Self {
        Value::Object(value)
    }
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(value: Option<T>) -> Self {
        value.map_or(Value::Null, Into::into)
    }
}

#[cfg(test)]
mod tests {
    use crate::{MAX_SAFE_INTEGER, Value, array, object, to_string};

    #[test]
    fn an_unsafe_integer_becomes_the_double_javascript_holds() {
        assert_eq!(Value::from(MAX_SAFE_INTEGER), Value::Int(MAX_SAFE_INTEGER));
        assert_eq!(
            Value::from(-MAX_SAFE_INTEGER),
            Value::Int(-MAX_SAFE_INTEGER)
        );
        assert_eq!(
            Value::from(MAX_SAFE_INTEGER + 2),
            Value::Real(9007199254740992.0)
        );
        assert_eq!(to_string(&Value::from(i64::MIN)), "-9223372036854776000");
    }

    #[test]
    fn macros_build_arrays_and_objects() {
        let pairs = vec![("a".to_owned(), Some("h".to_owned())), ("b".into(), None)];
        let value = object! {
            "list" => array!["x", 1_i64, Value::Null, &pairs],
            "empty" => object! {},
        };
        assert_eq!(
            to_string(&value),
            r#"{"list":["x",1,null,[["a","h"],["b",null]]],"empty":{}}"#
        );
    }
}
