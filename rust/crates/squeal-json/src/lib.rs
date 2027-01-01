//! JSON output byte-identical to `JSON.stringify` (spec 032 D9).
//!
//! A [`Value`] keeps integers ([`Value::Int`]) apart from reals ([`Value::Real`]) end to end, so a
//! count prints `3`, never `3.0`. Reals print by ECMAScript `Number::toString` ([`number`]).
//! Strings are JavaScript's, code units with lone surrogates kept ([`JsString`]). Objects keep
//! JavaScript's property order ([`Object`]). [`to_string`] is `JSON.stringify(v)`,
//! [`to_string_pretty`] is `JSON.stringify(v, null, 2)`, and [`parse`] is `JSON.parse`.

mod from;
mod jsonc;
mod number;
mod object;
mod parse;
mod places;
mod string;
mod write;

pub use jsonc::parse_jsonc;
pub use number::number;
pub use object::Object;
pub use parse::{ParseError, parse, parse_within};
pub use string::JsString;
pub use write::{quote, quote_js, to_string, to_string_pretty};

/// The largest integer JavaScript holds exactly, `Number.MAX_SAFE_INTEGER`.
pub const MAX_SAFE_INTEGER: i64 = (1 << 53) - 1;

/// A JSON value as JavaScript holds it, with integers kept apart from reals.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    /// An integer. Squeal's integers (counts, epoch milliseconds, ids) are safe JavaScript
    /// integers, within ±[`MAX_SAFE_INTEGER`]. [`parse`] and `From<i64>` give any other as a
    /// [`Value::Real`], as JavaScript would hold it; one built here directly is written as that
    /// double too (`9007199254740993` writes `9007199254740992`), never as its exact digits.
    Int(i64),
    /// A double. `NaN` and the infinities print `null`, as in `JSON.stringify`.
    Real(f64),
    String(JsString),
    Array(Vec<Value>),
    Object(Object),
}

/// `value[key]` and `value[index]` read `Null` where JavaScript reads `undefined`.
static NULL: Value = Value::Null;

impl Value {
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// A well-formed string's text; `None` for any other value or a string with a lone surrogate.
    pub fn as_str(&self) -> Option<&str> {
        self.as_js_str().and_then(JsString::as_str)
    }

    pub fn as_js_str(&self) -> Option<&JsString> {
        match self {
            Value::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&Object> {
        match self {
            Value::Object(object) => Some(object),
            _ => None,
        }
    }

    /// An object's property; `None` for a missing one or a value that is no object.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_object().and_then(|object| object.get(key))
    }

    /// Takes the value of `key` out of an object and leaves `null` there.
    pub fn take(&mut self, key: &str) -> Option<Value> {
        match self {
            Value::Object(object) => object.take(key),
            _ => None,
        }
    }
}

impl std::ops::Index<&str> for Value {
    type Output = Value;

    fn index(&self, key: &str) -> &Value {
        self.get(key).unwrap_or(&NULL)
    }
}

impl std::ops::Index<usize> for Value {
    type Output = Value;

    fn index(&self, index: usize) -> &Value {
        self.as_array()
            .and_then(|items| items.get(index))
            .unwrap_or(&NULL)
    }
}

impl PartialEq<&str> for Value {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == Some(*other)
    }
}

impl PartialEq<i64> for Value {
    fn eq(&self, other: &i64) -> bool {
        self.as_i64() == Some(*other)
    }
}

/// `[a, b, ...]` as a [`Value::Array`], each item through `Value::from`.
#[macro_export]
macro_rules! array {
    ($($item:expr),* $(,)?) => {
        $crate::Value::Array(vec![$($crate::Value::from($item)),*])
    };
}

/// `{ "key" => value, ... }` as a [`Value::Object`], inserted in order.
#[macro_export]
macro_rules! object {
    ($($key:expr => $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut object = $crate::Object::new();
        $(object.insert($key, $crate::Value::from($value));)*
        $crate::Value::Object(object)
    }};
}
