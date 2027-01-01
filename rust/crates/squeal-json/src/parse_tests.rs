use super::parse;
use crate::{JsString, Value, to_string};

fn round_trip(text: &str) -> String {
    to_string(&parse(text).unwrap_or_else(|e| panic!("{text:?}: {e}")))
}

#[test]
fn round_trips_as_json_stringify_of_json_parse() {
    // Each right side is JSON.stringify(JSON.parse(left)), the same on Node 26.13 and 22.19.
    let cases = [
        ("1.0", "1"),
        ("1e2", "100"),
        ("-0", "0"),
        ("-0.0", "0"),
        ("0.5e+2", "50"),
        ("2E-3", "0.002"),
        ("1.5e-6", "0.0000015"),
        ("9007199254740993", "9007199254740992"),
        ("18446744073709551615", "18446744073709552000"),
        // Review N2: this panicked in `i64::abs`.
        ("-9223372036854775808", "-9223372036854776000"),
        ("9223372036854775807", "9223372036854776000"),
        ("1e400", "null"),
        ("-1e400", "null"),
        (r#"{"b":1,"10":2,"2":3,"b":7}"#, r#"{"2":3,"10":2,"b":7}"#),
        ("[ 1 , \"\\u00e9\\n\" ]", "[1,\"é\\n\"]"),
        ("\"a\\/b\"", "\"a/b\""),
        (" \t\n\r[]\r\n", "[]"),
        (r#"{"a":{"a":[{}]}}"#, r#"{"a":{"a":[{}]}}"#),
        ("\"\\u0000\"", "\"\\u0000\""),
    ];
    for (text, expected) in cases {
        assert_eq!(round_trip(text), expected, "{text}");
    }
}

#[test]
fn keeps_lone_surrogates_in_values_and_keys() {
    // Review wave 1 B2; the same on Node 26.13 and 22.19.
    let cases = [
        (
            r#"{"\ud800":"\udc00x","k":["\uD83D\uDE00"]}"#,
            "{\"\\ud800\":\"\\udc00x\",\"k\":[\"\u{1F600}\"]}",
        ),
        (r#""\ud83d""#, r#""\ud83d""#),
        (r#""\ude00\ud83d""#, r#""\ude00\ud83d""#),
        (r#""\ud83d\ude00""#, "\"\u{1F600}\""),
    ];
    for (text, expected) in cases {
        assert_eq!(round_trip(text), expected, "{text}");
    }
    let Value::Object(object) = parse(r#"{"\ud800":1}"#).unwrap() else {
        panic!("an object");
    };
    let (key, _) = object.iter().next().unwrap();
    assert_eq!(*key, JsString::from_utf16(vec![0xD800]));
    // An escaped pair is one well-formed character.
    assert_eq!(
        parse(r#""\ud83d\ude00""#).unwrap().as_str(),
        Some("\u{1F600}")
    );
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
    assert_eq!(parse("1e400").unwrap(), Value::Real(f64::INFINITY));
}

#[test]
fn refuses_what_json_parse_refuses() {
    // Each is a SyntaxError for JSON.parse on Node 26.13 and 22.19.
    let refused = [
        "",
        "{",
        "[",
        "[1,]",
        "{'a':1}",
        "{\"a\":1,}",
        "{\"a\"}",
        "{\"a\" 1}",
        "[1 2]",
        "01",
        "-01",
        "1.",
        ".5",
        "-",
        "1e",
        "1e+",
        "+1",
        "NaN",
        "Infinity",
        "tru",
        "nul",
        " 1 x",
        "\"\\u12\"",
        "\"\\x\"",
        "\"a\u{1}b\"",
        "\"\t\"",
        "\"\\ud800",
        "\u{a0}1",
        "\u{feff}1",
    ];
    for text in refused {
        assert!(parse(text).is_err(), "{text:?}");
    }
}

#[test]
fn a_refusal_names_its_byte() {
    let error = parse("[1,]").unwrap_err();
    assert_eq!(
        error.to_string(),
        "invalid JSON at byte 3: expected a value"
    );
}

#[test]
fn refuses_nesting_deeper_than_its_limit() {
    let deep = format!("{}{}", "[".repeat(1_001), "]".repeat(1_001));
    assert_eq!(parse(&deep).unwrap_err().reason, "nested too deep");
    let fits = format!("{}{}", "[".repeat(1_000), "]".repeat(1_000));
    assert!(parse(&fits).is_ok());
}

/// A few names are compared one by one, more are found in a map (032-1385).
#[test]
fn a_repeated_name_keeps_its_first_place_and_its_last_value_in_any_object() {
    for names in [1, 2, 31, 32, 33, 34, 100] {
        for (first, again) in [(0, names), (names / 2, names), (names - 1, names), (0, 1)] {
            let mut list: Vec<_> = (0..names).map(|n| format!(r#""n{n}":{n}"#)).collect();
            list.insert(again, format!(r#""n{first}":"new""#));
            let want: Vec<_> = (0..names)
                .map(|n| match n == first && again > first {
                    true => format!(r#""n{n}":"new""#),
                    false => format!(r#""n{n}":{n}"#),
                })
                .collect();
            let text = format!("{{{}}}", list.join(","));
            assert_eq!(round_trip(&text), format!("{{{}}}", want.join(",")));
        }
    }
}
