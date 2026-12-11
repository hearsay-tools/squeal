//! `JSON.stringify` and `JSON.parse` as far as the keys need them.
//!
//! Key arrays hold strings, integers, `null` and arrays of those, where
//! `serde_json`'s output is `JSON.stringify`'s byte for byte (it escapes only
//! `"`, `\` and U+0000 to U+001F, as JavaScript does; research 2). A resolved
//! runner config is parsed and its fields written again (`configFieldHash`),
//! so that path follows JavaScript further: integer-like keys first, numbers
//! by ECMAScript `Number::toString`. Row 032-05's `squeal-json` owns the
//! general writer; this one serves the keys alone.

use serde_json::{Map, Value};

/// `JSON.stringify(value)`: no whitespace, the value's own key order.
pub fn stringify(value: &Value) -> String {
    let mut out = String::new();
    write(value, &mut out);
    out
}

fn write(value: &Value, out: &mut String) {
    match value {
        Value::Number(n) => out.push_str(&number_text(n.as_f64().unwrap_or(f64::NAN))),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            for (i, (key, item)) in map.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&string_text(key));
                out.push(':');
                write(item, out);
            }
            out.push('}');
        }
        // Strings, booleans and null: serde_json writes them as JavaScript does.
        other => out.push_str(&other.to_string()),
    }
}

/// `JSON.stringify(text)`.
pub fn string_text(text: &str) -> String {
    Value::from(text).to_string()
}

/// ECMAScript `Number::toString(x)` for a finite number; `null` otherwise, as
/// `JSON.stringify` writes NaN and the infinities.
pub fn number_text(x: f64) -> String {
    if !x.is_finite() {
        return "null".to_owned();
    }
    if x == 0.0 {
        return "0".to_owned();
    }
    if x < 0.0 {
        return format!("-{}", number_text(-x));
    }
    // Rust's `{:e}` gives the shortest digits that read back as `x`, as ECMAScript asks.
    let exp_form = format!("{x:e}");
    let (mantissa, exponent) = exp_form.split_once('e').unwrap_or((&exp_form, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let k = i64::try_from(digits.len()).unwrap_or(i64::MAX);
    // x = 0.d1d2...dk * 10^n
    let n = exponent.parse::<i64>().unwrap_or(0) + 1;
    let zeros = |count: i64| "0".repeat(usize::try_from(count).unwrap_or(0));
    if k <= n && n <= 21 {
        return format!("{digits}{}", zeros(n - k));
    }
    if 0 < n && n <= 21 {
        let (int, frac) = digits.split_at(usize::try_from(n).unwrap_or(0));
        return format!("{int}.{frac}");
    }
    if -6 < n && n <= 0 {
        return format!("0.{}{digits}", zeros(-n));
    }
    let e = n - 1;
    let sign = if e < 0 { '-' } else { '+' };
    let (first, rest) = digits.split_at(1);
    let rest = if rest.is_empty() {
        String::new()
    } else {
        format!(".{rest}")
    };
    format!("{first}{rest}e{sign}{}", e.abs())
}

/// `JSON.parse(text)`, with each object's keys in JavaScript's own order;
/// `None` where serde_json refuses the text (lone surrogate escapes and
/// numbers beyond f64, which JavaScript reads, are refused here too).
pub fn parse(text: &str) -> Option<Value> {
    serde_json::from_str::<Value>(text).ok().map(js_key_order)
}

/// A value with every object's keys in JavaScript's order: array-index keys
/// (`"0"` to `"4294967294"`) first, ascending, then the rest as inserted.
pub fn js_key_order(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(js_key_order).collect()),
        Value::Object(map) => Value::Object(order_map(map)),
        other => other,
    }
}

fn order_map(map: Map<String, Value>) -> Map<String, Value> {
    let mut indexed: Vec<(u32, String, Value)> = Vec::new();
    let mut named: Vec<(String, Value)> = Vec::new();
    for (key, item) in map {
        let item = js_key_order(item);
        match array_index(&key) {
            Some(i) => indexed.push((i, key, item)),
            None => named.push((key, item)),
        }
    }
    indexed.sort_by_key(|(i, _, _)| *i);
    indexed
        .into_iter()
        .map(|(_, k, v)| (k, v))
        .chain(named)
        .collect()
}

/// The array index a key names: a canonical decimal below 2^32 - 1.
fn array_index(key: &str) -> Option<u32> {
    let index: u32 = key.parse().ok()?;
    (index != u32::MAX && index.to_string() == key).then_some(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_ecmascript_writes_them() {
        let cases: [(f64, &str); 12] = [
            (3.0, "3"),
            (-0.0, "0"),
            (1e20, "100000000000000000000"),
            (1e21, "1e+21"),
            (0.0000015, "0.0000015"),
            (1e-7, "1e-7"),
            (1_797_000_653_556.0, "1797000653556"),
            (1_152_921_504_606_847_000.0, "1152921504606847000"),
            (123.456, "123.456"),
            (-1.5e-9, "-1.5e-9"),
            (1.2345e25, "1.2345e+25"),
            (f64::NAN, "null"),
        ];
        for (x, text) in cases {
            assert_eq!(number_text(x), text, "{x:e}");
        }
    }

    #[test]
    fn parse_puts_index_keys_first() {
        let value = parse(r#"{"b":1,"10":2,"9":3,"a":{"1":4,"01":5,"0":6},"b":7}"#).unwrap();
        assert_eq!(
            stringify(&value),
            r#"{"9":3,"10":2,"b":7,"a":{"0":6,"1":4,"01":5}}"#
        );
        assert_eq!(
            stringify(&parse("[1.0,-0,1e2,\"\\u0001\u{2028}\"]").unwrap()),
            "[1,0,100,\"\\u0001\u{2028}\"]"
        );
    }
}
