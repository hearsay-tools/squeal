//! The stored reason shared by outstanding, unknown files and daemon notes.

use squeal_json::{JsString, Value, parse, to_string};
use squeal_store::stored_not_run;

const LEGACY: &str = r#"remote box unreachable; not run here (whenLost "not-run")"#;

fn decode(stored: Option<&str>, sentence: &JsString) -> Option<String> {
    let stored = stored.map(|raw| parse(raw).unwrap());
    stored_not_run(stored.as_ref(), sentence)
        .as_ref()
        .map(to_string)
}

#[test]
fn null_suppresses_legacy_but_missing_or_unknown_does_not() {
    let sentence = JsString::from(LEGACY);
    for stored in [None, Some(r#"{"kind":"future"}"#)] {
        assert_eq!(
            decode(stored, &sentence).as_deref(),
            Some(r#"{"kind":"remote-unreachable","remote":"box"}"#)
        );
    }
    assert_eq!(stored_not_run(Some(&Value::Null), &sentence), None);
}

#[test]
fn several_keeps_valid_parts_in_order_and_rebuilds_their_fields_before_trying_legacy() {
    let stored = r#"{"kind":"several","reasons":[
        {"note":"cut \ud800","kind":"container","extra":1},
        {"kind":"future"},
        {"kind":"pool-full","pool":"p","remote":"r","whenFull":"wait","counts":null},
        {"kind":"several","reasons":[{"kind":"cancelled"}]},
        {"whenFull":"wait","pool":"p","kind":"pool-full","remote":"r","extra":1},
        {"kind":"cancelled"}
    ]}"#;
    assert_eq!(
        decode(Some(stored), &JsString::from(LEGACY)).as_deref(),
        Some(concat!(
            r#"{"kind":"several","reasons":[{"kind":"container","note":"cut \ud800"},"#,
            r#"{"kind":"pool-full","remote":"r","pool":"p","whenFull":"wait"},"#,
            r#"{"kind":"cancelled"}]}"#,
        ))
    );
}

#[test]
fn several_collapses_one_survivor_and_falls_back_only_with_none() {
    let sentence = JsString::from(LEGACY);
    let one = r#"{"kind":"several","reasons":[{"kind":"constructor"},{"kind":"cancelled"}]}"#;
    assert_eq!(
        decode(Some(one), &sentence).as_deref(),
        Some(r#"{"kind":"cancelled"}"#)
    );
    let none = r#"{"kind":"several","reasons":[{"kind":"constructor"},null]}"#;
    assert_eq!(decode(Some(none), &sentence), decode(None, &sentence));
}

#[test]
fn legacy_run_and_plan_capture_original_utf16_units() {
    for (json, expected) in [
        (
            r#""remote b\ud800x unreachable during the run of 12 files (cut 😀 \udc00); not run here (whenLost \"not-run\")""#,
            r#"{"kind":"remote-lost","remote":"b\ud800x","files":12,"why":"cut 😀 \udc00","whenLost":"not-run"}"#,
        ),
        (
            r#""😀 remote \udc00 unreachable since 12:\ud800 (timeout \udfff); not planned here (whenLost \"not-run\")""#,
            r#"{"kind":"not-planned","remote":"\udc00","state":"unreachable","why":"timeout \udfff","since":"12:\ud800"}"#,
        ),
    ] {
        let sentence = parse(json).unwrap();
        assert_eq!(
            decode(None, sentence.as_js_str().unwrap()).as_deref(),
            Some(expected)
        );
    }
}

#[test]
fn legacy_requires_the_not_run_marker_and_prefers_a_run_to_a_plan() {
    let run = "remote box refused (); not run here";
    assert_eq!(decode(None, &JsString::from(run)), None);
    let both = format!(r#"remote box refused: old; not planned here (whenLost "not-run"); {run}"#);
    assert_eq!(
        decode(None, &JsString::from(both)).as_deref(),
        Some(r#"{"kind":"remote-refused","remote":"box","why":""}"#)
    );
}

#[test]
fn post_run_proof_refusals_do_not_become_retryable_outages_on_restart() {
    let stored =
        r#"{"kind":"remote-refused","remote":"box","why":"unsynced input","proofRefused":true}"#;
    assert_eq!(
        decode(Some(stored), &JsString::from(LEGACY)).as_deref(),
        Some(stored)
    );
}
