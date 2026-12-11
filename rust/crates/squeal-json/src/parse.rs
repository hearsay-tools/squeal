//! `JSON.parse`, giving the [`Value`] JavaScript would hold.

use std::fmt;

use crate::{MAX_SAFE_INTEGER, Object, Value};

/// Text that `JSON.parse` would refuse.
#[derive(Debug)]
pub struct ParseError(serde_json::Error);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid JSON: {}", self.0)
    }
}

impl std::error::Error for ParseError {}

/// `text` parsed as `JSON.parse` does: a literal integer within `Number.MAX_SAFE_INTEGER` is a
/// [`Value::Int`]; any other number is the nearest double, a [`Value::Real`] (`1.0` prints `1`,
/// `9007199254740993` prints `9007199254740992`). A repeated key keeps its first place and its
/// last value; objects enumerate in JavaScript's order ([`Object`]).
///
/// One difference: a number beyond the double range (`1e400`) is refused, where `JSON.parse`
/// gives `Infinity`. `JSON.stringify` writes `null` for `Infinity`, so no text Squeal wrote
/// holds one.
pub fn parse(text: &str) -> Result<Value, ParseError> {
    serde_json::from_str::<serde_json::Value>(text)
        .map(from_serde)
        .map_err(ParseError)
}

fn from_serde(value: serde_json::Value) -> Value {
    match value {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(b),
        serde_json::Value::Number(n) => match n.as_i64() {
            // A range test, not `abs`: `i64::MIN` has no positive counterpart (review N2).
            Some(i) if (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&i) => Value::Int(i),
            Some(i) => Value::Real(i as f64),
            // A u64 above i64::MAX, or a number with a fraction or exponent. serde_json's
            // `float_roundtrip` parses the text to the nearest double, as JavaScript does.
            None => Value::Real(
                n.as_f64()
                    .expect("a JSON number without arbitrary precision"),
            ),
        },
        serde_json::Value::String(s) => Value::String(s),
        serde_json::Value::Array(items) => {
            Value::Array(items.into_iter().map(from_serde).collect())
        }
        serde_json::Value::Object(map) => Value::Object(Object::from_unique(
            map.into_iter().map(|(k, v)| (k, from_serde(v))).collect(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::parse;
    use crate::{Value, to_string};

    fn round_trip(text: &str) -> String {
        to_string(&parse(text).expect("valid JSON"))
    }

    #[test]
    fn round_trips_as_json_stringify_of_json_parse() {
        // Each right side is Node 26.13's JSON.stringify(JSON.parse(left)).
        let cases = [
            ("1.0", "1"),
            ("1e2", "100"),
            ("-0", "0"),
            ("1.5e-6", "0.0000015"),
            ("9007199254740993", "9007199254740992"),
            ("18446744073709551615", "18446744073709552000"),
            // Review N2: this panicked in `i64::abs`.
            ("-9223372036854775808", "-9223372036854776000"),
            ("9223372036854775807", "9223372036854776000"),
            (r#"{"b":1,"10":2,"2":3,"b":7}"#, r#"{"2":3,"10":2,"b":7}"#),
            ("[ 1 , \"\\u00e9\\n\" ]", "[1,\"é\\n\"]"),
        ];
        for (text, expected) in cases {
            assert_eq!(round_trip(text), expected, "{text}");
        }
    }

    #[test]
    fn keeps_safe_integers_as_integers() {
        assert_eq!(
            parse("9007199254740991").unwrap(),
            Value::Int(9007199254740991)
        );
        assert_eq!(
            parse("-9007199254740991").unwrap(),
            Value::Int(-9007199254740991)
        );
        assert_eq!(parse("2.5").unwrap(), Value::Real(2.5));
    }

    #[test]
    fn refuses_what_json_parse_refuses() {
        for text in ["", "{", "[1,]", "{'a':1}", "01", "NaN"] {
            assert!(parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn refuses_a_number_beyond_the_double_range() {
        // `JSON.parse("1e400")` is `Infinity`; see `parse`'s one difference.
        assert!(parse("1e400").is_err());
    }
}
