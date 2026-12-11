//! JavaScript text and value tests the validators share: problem texts as [`JsString`] (a key
//! or glob may hold a lone surrogate), `JSON.stringify`, `\s`, `\p{Cc}` and the number tests.

use squeal_json::{JsString, Value};

/// A part of a problem text.
pub(crate) trait Piece {
    fn push_to(&self, out: &mut JsString);
}

impl Piece for str {
    fn push_to(&self, out: &mut JsString) {
        out.push_str(self);
    }
}

impl Piece for String {
    fn push_to(&self, out: &mut JsString) {
        out.push_str(self);
    }
}

impl Piece for JsString {
    fn push_to(&self, out: &mut JsString) {
        out.push_js(self);
    }
}

impl<T: Piece + ?Sized> Piece for &T {
    fn push_to(&self, out: &mut JsString) {
        (**self).push_to(out);
    }
}

/// A template literal: the parts concatenated as one [`JsString`].
macro_rules! js {
    ($($part:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut out = squeal_json::JsString::new();
        $($crate::text::Piece::push_to(&$part, &mut out);)*
        out
    }};
}
pub(crate) use js;

/// `JSON.stringify(value)`.
pub(crate) fn stringify(value: &Value) -> String {
    squeal_json::to_string(value)
}

/// `JSON.stringify(value)`, `undefined` for a missing one, as a template literal prints it.
pub(crate) fn show(value: Option<&Value>) -> String {
    value.map_or_else(|| "undefined".to_owned(), stringify)
}

/// `JSON.stringify(text)`.
pub(crate) fn quote(text: &JsString) -> String {
    squeal_json::quote_js(text)
}

/// The code units of `text`.
pub(crate) fn units(text: &JsString) -> Vec<u16> {
    text.units().collect()
}

/// `text` is exactly `word`.
pub(crate) fn is(text: &JsString, word: &str) -> bool {
    text.as_str() == Some(word)
}

/// JavaScript's `\s` and what `trim` removes: WhiteSpace and LineTerminator (ECMA-262 12.2, 12.3).
pub(crate) fn is_space(unit: u16) -> bool {
    matches!(
        unit,
        0x09..=0x0D
            | 0x20
            | 0xA0
            | 0x1680
            | 0x2000..=0x200A
            | 0x2028
            | 0x2029
            | 0x202F
            | 0x205F
            | 0x3000
            | 0xFEFF
    )
}

/// `/\p{Cc}/u.test(text)`: a C0 or C1 control character, all in the BMP.
pub(crate) fn has_control(text: &JsString) -> bool {
    text.units().any(|u| matches!(u, 0x00..=0x1F | 0x7F..=0x9F))
}

/// `typeof value === "string"`.
pub(crate) fn string(value: Option<&Value>) -> Option<&JsString> {
    value.and_then(Value::as_js_str)
}

/// `Array.isArray(v) && v.every((s) => typeof s === "string")`: the strings.
pub(crate) fn strings(value: &Value) -> Option<Vec<&JsString>> {
    value
        .as_array()?
        .iter()
        .map(Value::as_js_str)
        .collect::<Option<Vec<_>>>()
}

/// A number's value as JavaScript holds it.
pub(crate) fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

/// `typeof v === "number" && Number.isFinite(v)`.
pub(crate) fn finite(value: &Value) -> Option<f64> {
    number(value).filter(|x| x.is_finite())
}

/// `Number.isInteger(v)`.
pub(crate) fn integer(value: &Value) -> Option<f64> {
    finite(value).filter(|x| x.fract() == 0.0)
}

/// `Number.isSafeInteger(v)`.
pub(crate) fn safe_integer(value: &Value) -> Option<f64> {
    integer(value).filter(|x| x.abs() <= squeal_json::MAX_SAFE_INTEGER as f64)
}

/// `Number.isInteger(v) && v > 0`.
pub(crate) fn positive_integer(value: &Value) -> bool {
    integer(value).is_some_and(|x| x > 0.0)
}

/// `isRecord(v)`: a JSON object, not `null` and not an array.
pub(crate) fn record(value: Option<&Value>) -> Option<&squeal_json::Object> {
    value.and_then(Value::as_object)
}
