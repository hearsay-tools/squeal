//! Row 032-19: every line of `test/contracts/status-work/work.jsonl` reproduced.
//!
//! Each line names a TypeScript function (`kind`), its input and its output, or what it threw
//! (`{"throws": ...}`). The line, its input and its zone are read strictly: a missing field, or
//! one of another type, fails the case with its path, so a malformed line can never replay as
//! the original. The input decodes into the crate's views, as a snapshot value would, and the
//! port's output, written as `JSON.stringify` text, must equal the line's byte for byte. A case
//! with a `zone` reads the offsets Node used at the input's numbers; any other instant, or a
//! clock read in a case without a zone, fails. A kind with no port fails.

mod golden_lines;
#[path = "work_golden/replay.rs"]
mod replay;

use std::collections::HashMap;

use golden_lines::{
    NOT_OBJECTS, each_fails, golden, line_named, mutated, parse, replays_all, revive,
};
use squeal_json::{JsString, Value};
use squeal_text::decode::{Decoded, Fields, list, number, text, wrong};
use squeal_text::zone::Zone;

const GOLDEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../test/contracts/status-work/work.jsonl"
);

/// The offsets Node used at a case's numbers.
struct Recorded(HashMap<u64, f64>);

impl Zone for Recorded {
    fn offset_ms(&self, t: f64) -> f64 {
        *self
            .0
            .get(&t.to_bits())
            .unwrap_or_else(|| panic!("no offset recorded at {t}"))
    }
}

/// `[t, offset]` at `what`, each read with its index in the path.
fn pair(value: &Value, what: &str) -> Decoded<(f64, f64)> {
    match value.as_array().map(Vec::as_slice) {
        Some([t, offset]) => Ok((
            number(t, &format!("{what}[0]"))?,
            number(offset, &format!("{what}[1]"))?,
        )),
        _ => Err(wrong(what, value)),
    }
}

/// `zone?: {tz: string, offsets: [t, offset][]}`; missing is a zone no clock read may use.
fn zone_of(line: &Fields) -> Decoded<Recorded> {
    let offsets = line.opt("zone", |v, w| {
        let zone = Fields::of(v, w)?;
        zone.req("tz", text)?;
        zone.req("offsets", |v, w| list(v, w, pair))
    })?;
    Ok(Recorded(
        offsets
            .into_iter()
            .flatten()
            .map(|(t, offset)| ((t + 0.0).to_bits(), offset))
            .collect(),
    ))
}

/// One golden line, `{kind, name, input, zone?, output}`, read strictly.
struct Case {
    kind: JsString,
    input: Value,
    zone: Recorded,
    output: Value,
}

fn case_of(line: &Value) -> Decoded<Case> {
    let f = Fields::of(line, "case")?;
    let kind = f.req("kind", text)?;
    f.req("name", text)?;
    Ok(Case {
        kind,
        input: revive(f.req("input", |v, _| Ok(v.clone()))?),
        zone: zone_of(&f)?,
        output: f.req("output", |v, _| Ok(v.clone()))?,
    })
}

/// The line replayed through the port: `Err` names the first malformed field, or the difference.
fn check(line: &Value) -> Result<(), String> {
    let case = case_of(line).map_err(|e| e.0)?;
    let input = Fields::of(&case.input, "input").map_err(|e| e.0)?;
    let actual = replay::run(&case.kind.to_string(), &input, &case.zone).map_err(|e| e.0)?;
    let expected = squeal_json::to_string(&case.output);
    let actual = squeal_json::to_string(&actual);
    if expected == actual {
        Ok(())
    } else {
        Err(format!("expected {expected}\n  actual   {actual}"))
    }
}

fn cases() -> Vec<Value> {
    golden(GOLDEN, "status-work")
}

#[test]
fn every_golden_line_is_reproduced() {
    replays_all(&cases(), 500, check);
}

#[test]
fn options_of_another_type_fail() {
    let line = line_named(&cases(), "outstandingLines", "no field, alive, not listed");
    let options = |json: &str| mutated(&line, &["input"], "options", Some(parse(json)));
    let mut mutants: Vec<(Value, &str)> = NOT_OBJECTS
        .iter()
        .map(|json| (options(json), "input.options"))
        .collect();
    mutants.extend([
        (options(r#"{"all":1}"#), "input.options.all"),
        (options(r#"{"all":null}"#), "input.options.all"),
        (options(r#"{"base":null}"#), "input.options.base"),
        (options(r#"{"base":7}"#), "input.options.base"),
        (options(r#"{"locked":"yes"}"#), "input.options.locked"),
    ]);
    each_fails(check, &line, &mutants);
}

#[test]
fn input_of_another_type_or_missing_fails() {
    // Every argument of this case is optional: a lenient read would replay any non-object.
    let line = line_named(&cases(), "batchText", "none");
    let mut mutants: Vec<(Value, &str)> = NOT_OBJECTS
        .iter()
        .map(|json| (mutated(&line, &[], "input", Some(parse(json))), "input"))
        .collect();
    mutants.push((mutated(&line, &[], "input", None), "case.input: missing"));
    each_fails(check, &line, &mutants);
}

#[test]
fn a_required_nullable_field_is_present_and_null_or_its_type() {
    let line = line_named(&cases(), "startStoppedText", "no time");
    let since = |json: &str| mutated(&line, &["input"], "since", Some(parse(json)));
    let mut mutants = vec![(
        mutated(&line, &["input"], "since", None),
        "input.since: missing",
    )];
    for json in ["true", "[]", "\"x\"", "{}"] {
        mutants.push((since(json), "input.since"));
    }
    each_fails(check, &line, &mutants);
}

#[test]
fn recorded_zones_decode_strictly() {
    let line = line_named(&cases(), "outstandingLines", "no field, alive, not listed");
    let zone = |json: &str| mutated(&line, &[], "zone", Some(parse(json)));
    let offsets = |json: &str| zone(&format!(r#"{{"tz":"Europe/Warsaw","offsets":{json}}}"#));
    let mut mutants: Vec<(Value, &str)> = NOT_OBJECTS
        .iter()
        .map(|json| (zone(json), "case.zone"))
        .collect();
    mutants.extend([
        (
            zone(r#"{"tz":"Europe/Warsaw"}"#),
            "case.zone.offsets: missing",
        ),
        (zone(r#"{"offsets":[]}"#), "case.zone.tz: missing"),
        (zone(r#"{"tz":null,"offsets":[]}"#), "case.zone.tz"),
        (offsets("true"), "case.zone.offsets"),
        (offsets("42"), "case.zone.offsets"),
        (offsets("{}"), "case.zone.offsets"),
        (offsets("null"), "case.zone.offsets"),
        (offsets("[[6,3600000],3]"), "case.zone.offsets[1]"),
        (offsets("[[6]]"), "case.zone.offsets[0]"),
        (offsets("[[6,3600000,1]]"), "case.zone.offsets[0]"),
        (offsets(r#"[[6,"1h"]]"#), "case.zone.offsets[0][1]"),
        (offsets("[[null,3600000]]"), "case.zone.offsets[0][0]"),
    ]);
    each_fails(check, &line, &mutants);
}

#[test]
fn a_line_without_its_fields_fails() {
    // `stepCommand` gives `null` here: a missing output read as `null` would replay.
    let line = line_named(&cases(), "stepCommand", "none");
    let mut mutants: Vec<(Value, &str)> = ["kind", "name", "input", "output"]
        .into_iter()
        .zip([
            "case.kind: missing",
            "case.name: missing",
            "case.input: missing",
            "case.output: missing",
        ])
        .map(|(key, path)| (mutated(&line, &[], key, None), path))
        .collect();
    mutants.push((mutated(&line, &[], "name", Some(Value::Null)), "case.name"));
    mutants.push((mutated(&line, &[], "kind", Some(parse("7"))), "case.kind"));
    mutants.push((Value::Array(Vec::new()), "case"));
    each_fails(check, &line, &mutants);
}
