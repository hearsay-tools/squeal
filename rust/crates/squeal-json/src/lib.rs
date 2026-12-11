//! JSON output byte-identical to `JSON.stringify` (spec 032 D9).
//!
//! A [`Value`] keeps integers ([`Value::Int`]) apart from reals ([`Value::Real`]) end to end, so a
//! count prints `3`, never `3.0`. Reals print by ECMAScript `Number::toString` ([`number`]).
//! Objects keep JavaScript's property order ([`Object`]). [`to_string`] is `JSON.stringify(v)`,
//! [`to_string_pretty`] is `JSON.stringify(v, null, 2)`, and [`parse`] is `JSON.parse`.

mod number;
mod object;
mod parse;
mod write;

pub use number::number;
pub use object::Object;
pub use parse::{ParseError, parse};
pub use write::{quote, to_string, to_string_pretty};

/// A JSON value as JavaScript holds it, with integers kept apart from reals.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    /// An integer. Squeal's integers (counts, epoch milliseconds, ids) are safe JavaScript
    /// integers, below 2^53 in magnitude; [`parse`] gives a larger one as a [`Value::Real`],
    /// as `JSON.parse` would.
    Int(i64),
    /// A double. `NaN` and the infinities print `null`, as in `JSON.stringify`.
    Real(f64),
    String(String),
    Array(Vec<Value>),
    Object(Object),
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Value::Bool(value)
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Value::Int(value)
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Value::Real(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Value::String(value.to_owned())
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Value::String(value)
    }
}

impl From<Vec<Value>> for Value {
    fn from(value: Vec<Value>) -> Self {
        Value::Array(value)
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
