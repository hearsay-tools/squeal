//! Row 032-21: every line of `test/contracts/status-detail/detail.jsonl` reproduced.
//!
//! Each line names a TypeScript function (`kind`), its input and its output, or what it threw.
//! The line, its input and its collation are read strictly: a missing field, or one of another
//! type, fails the case with its path, so a malformed line can never replay as the original.
//! The input decodes into the crate's views as a snapshot value would, and the port's output,
//! written as `JSON.stringify` text, must equal the line's byte for byte. A case with
//! `collation` answers `localeCompare` from the signs Node gave; any other pair, or a comparison
//! in a case without them, fails. A kind with no port fails.

mod golden_lines;
#[path = "detail/replay.rs"]
mod replay;

use golden_lines::{
    NOT_OBJECTS, each_fails, golden, line_named, mutated, parse, replays_all, revive,
};
use squeal_json::{JsString, Value};
use squeal_text::decode::{Decoded, Fields, text};

const GOLDEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../test/contracts/status-detail/detail.jsonl"
);

/// One golden line, `{kind, name, input, collation?, output}`, read strictly.
struct Case {
    kind: JsString,
    input: Value,
    collation: replay::Recorded,
    output: Value,
}

fn case_of(line: &Value) -> Decoded<Case> {
    let f = Fields::of(line, "case")?;
    let kind = f.req("kind", text)?;
    f.req("name", text)?;
    Ok(Case {
        kind,
        input: revive(f.req("input", |v, _| Ok(v.clone()))?),
        collation: replay::Recorded::of(&f)?,
        output: f.req("output", |v, _| Ok(v.clone()))?,
    })
}

/// The line replayed through the port: `Err` names the first malformed field, or the difference.
fn check(line: &Value) -> Result<(), String> {
    let case = case_of(line).map_err(|e| e.0)?;
    let input = Fields::of(&case.input, "input").map_err(|e| e.0)?;
    let actual = replay::run(&case.kind.to_string(), &input, &case.collation).map_err(|e| e.0)?;
    let expected = squeal_json::to_string(&case.output);
    let actual = squeal_json::to_string(&actual);
    if expected == actual {
        Ok(())
    } else {
        Err(format!("expected {expected}\n  actual   {actual}"))
    }
}

fn cases() -> Vec<Value> {
    golden(GOLDEN, "status-detail")
}

#[test]
fn every_golden_line_is_reproduced() {
    replays_all(&cases(), 215, check);
}

#[test]
fn no_import_wait_without_a_test_file() {
    let line = line_named(&cases(), "coverageStatusLines", "both checks");
    let actual = mutated(
        &line,
        &["input", "s", "code", "coverage"],
        "waitingForImports",
        Some(parse(r#"{"files":6234,"testFiles":0}"#)),
    );
    check(&actual).unwrap();
}

#[test]
fn input_of_another_type_or_missing_fails() {
    // Every argument of these cases is optional: a lenient read would replay any non-object.
    let cases = cases();
    for (kind, name) in [("commitHiddenParts", "none"), ("runtimeFilesLines", "none")] {
        let line = line_named(&cases, kind, name);
        let mut mutants: Vec<(Value, &str)> = NOT_OBJECTS
            .iter()
            .map(|json| (mutated(&line, &[], "input", Some(parse(json))), "input"))
            .collect();
        mutants.push((mutated(&line, &[], "input", None), "case.input: missing"));
        each_fails(check, &line, &mutants);
    }
}

#[test]
fn arguments_of_another_type_fail_with_their_path() {
    let cases = cases();
    let line = line_named(&cases, "remoteLines", "none");
    let s = |json: &str| mutated(&line, &["input"], "s", Some(parse(json)));
    let mut mutants: Vec<(Value, &str)> = NOT_OBJECTS
        .iter()
        .map(|json| (s(json), "input.s"))
        .collect();
    mutants.push((s(r#"{"remote":7}"#), "input.s.remote"));
    mutants.push((mutated(&line, &["input"], "s", None), "input.s: missing"));
    each_fails(check, &line, &mutants);

    let line = line_named(&cases, "commitHiddenParts", "none");
    let mutants = [(
        mutated(&line, &["input"], "line", Some(Value::Null)),
        "input.line",
    )];
    each_fails(check, &line, &mutants);
}

#[test]
fn a_required_nullable_field_is_present_and_null_or_its_type() {
    let line = line_named(&cases(), "shortCommit", "none");
    let commit = |json: &str| mutated(&line, &["input"], "commit", Some(parse(json)));
    let mut mutants = vec![(
        mutated(&line, &["input"], "commit", None),
        "input.commit: missing",
    )];
    for json in ["true", "42", "[]", "{}"] {
        mutants.push((commit(json), "input.commit"));
    }
    each_fails(check, &line, &mutants);
}

#[test]
fn recorded_collations_decode_strictly() {
    let line = line_named(&cases(), "hiddenParts", "every part");
    let pairs = line["collation"].as_array().unwrap().clone();
    // The recorded pairs with the second replaced by `json`.
    let second = |json: &str| {
        let mut pairs = pairs.clone();
        pairs[1] = parse(json);
        mutated(&line, &[], "collation", Some(Value::Array(pairs)))
    };
    let mut mutants: Vec<(Value, &str)> = ["true", "42", "{}", "null", "\"x\""]
        .iter()
        .map(|json| {
            (
                mutated(&line, &[], "collation", Some(parse(json))),
                "case.collation",
            )
        })
        .collect();
    mutants.extend([
        (second("7"), "case.collation[1]"),
        (second(r#"["a","b"]"#), "case.collation[1]"),
        (second(r#"["a","b",1,2]"#), "case.collation[1]"),
        (second(r#"[1,"b",1]"#), "case.collation[1][0]"),
        (second(r#"["a",null,1]"#), "case.collation[1][1]"),
        (second(r#"["a","b","1"]"#), "case.collation[1][2]"),
    ]);
    each_fails(check, &line, &mutants);
}

#[test]
fn a_line_without_its_fields_fails() {
    let line = line_named(&cases(), "runtimeFilesLines", "none");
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
    mutants.push((Value::Array(Vec::new()), "case"));
    each_fails(check, &line, &mutants);
}
