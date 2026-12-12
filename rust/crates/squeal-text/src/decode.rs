//! Reading a view's fields from a snapshot value: a value of the wrong type is an error, never
//! filtered or defaulted; a missing optional field is `None`.

use squeal_json::{JsString, Object, Value};

/// A field of the wrong type or missing, by its path in the value.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodeError(pub String);

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DecodeError {}

pub type Decoded<T> = Result<T, DecodeError>;

pub fn wrong(what: &str, value: &Value) -> DecodeError {
    DecodeError(format!("{what}: not the expected type: {value:?}"))
}

pub fn object<'a>(value: &'a Value, what: &str) -> Decoded<&'a Object> {
    value.as_object().ok_or_else(|| wrong(what, value))
}

/// A number, `Int` or `Real`, as the double JavaScript holds.
pub fn number(value: &Value, what: &str) -> Decoded<f64> {
    match value {
        Value::Int(n) => Ok(*n as f64),
        Value::Real(x) => Ok(*x),
        other => Err(wrong(what, other)),
    }
}

pub fn text(value: &Value, what: &str) -> Decoded<JsString> {
    value.as_js_str().cloned().ok_or_else(|| wrong(what, value))
}

pub fn boolean(value: &Value, what: &str) -> Decoded<bool> {
    value.as_bool().ok_or_else(|| wrong(what, value))
}

/// A field TypeScript types as the literal `true` (`self?: true`): `false` is the wrong type.
pub fn only_true(value: &Value, what: &str) -> Decoded<bool> {
    match value {
        Value::Bool(true) => Ok(true),
        other => Err(wrong(what, other)),
    }
}

pub fn list<T>(
    value: &Value,
    what: &str,
    item: impl Fn(&Value, &str) -> Decoded<T>,
) -> Decoded<Vec<T>> {
    let items = value.as_array().ok_or_else(|| wrong(what, value))?;
    items
        .iter()
        .enumerate()
        .map(|(i, v)| item(v, &format!("{what}[{i}]")))
        .collect()
}

pub fn texts(value: &Value, what: &str) -> Decoded<Vec<JsString>> {
    list(value, what, text)
}

/// One of `names`, by its text.
pub fn one_of<T: Copy>(value: &Value, what: &str, names: &[(&str, T)]) -> Decoded<T> {
    let name = value.as_str().ok_or_else(|| wrong(what, value))?;
    names
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| *t)
        .ok_or_else(|| wrong(what, value))
}

/// The fields of one object, read by name with the object's path in each error.
pub struct Fields<'a> {
    object: &'a Object,
    what: String,
}

impl<'a> Fields<'a> {
    pub fn of(value: &'a Value, what: &str) -> Decoded<Self> {
        Ok(Fields {
            object: object(value, what)?,
            what: what.to_owned(),
        })
    }

    fn path(&self, key: &str) -> String {
        format!("{}.{key}", self.what)
    }

    /// A required field read by `read`.
    pub fn req<T>(&self, key: &str, read: impl Fn(&Value, &str) -> Decoded<T>) -> Decoded<T> {
        match self.object.get(key) {
            Some(v) => read(v, &self.path(key)),
            None => Err(DecodeError(format!("{}: missing", self.path(key)))),
        }
    }

    /// An optional field (`key?: T`): `None` when missing; `null` is the wrong type.
    pub fn opt<T>(
        &self,
        key: &str,
        read: impl Fn(&Value, &str) -> Decoded<T>,
    ) -> Decoded<Option<T>> {
        self.object
            .get(key)
            .map(|v| read(v, &self.path(key)))
            .transpose()
    }

    /// A required nullable field (`key: T | null`).
    pub fn nullable<T>(
        &self,
        key: &str,
        read: impl Fn(&Value, &str) -> Decoded<T>,
    ) -> Decoded<Option<T>> {
        self.req(key, |v, what| {
            if v.is_null() {
                Ok(None)
            } else {
                read(v, what).map(Some)
            }
        })
    }

    /// An optional nullable field (`key?: T | null`), `None` for either.
    pub fn opt_nullable<T>(
        &self,
        key: &str,
        read: impl Fn(&Value, &str) -> Decoded<T>,
    ) -> Decoded<Option<T>> {
        match self.object.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => read(v, &self.path(key)).map(Some),
        }
    }
}
