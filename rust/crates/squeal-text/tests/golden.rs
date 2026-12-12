//! Row 032-17: every line of `test/contracts/status-text/text.jsonl` reproduced.
//!
//! Each line names a TypeScript function (`kind`), its input and its output. The input decodes
//! into the crate's views, as a snapshot value would, and the Rust port's output, written as
//! `JSON.stringify` text, must equal the line's byte for byte. A case with a `zone` reads the
//! offsets Node used at its instants; any other instant, or a clock read in a case without a
//! zone, fails. A kind with no port fails.

use std::collections::HashMap;

use squeal_json::{JsString, Object, Value};
use squeal_text::check::{CheckId, format_check, parse_check};
use squeal_text::decode::{Decoded, number, text, texts};
use squeal_text::group::{
    followed_groups_text, group_run_text, group_tier_lines, group_when_text, requested_of,
};
use squeal_text::retry::{
    RECORDED_UNKNOWN_TEXT, RetryCommandWords, ago_text, busy_load, hold_text, load_per_cpu_text,
    load_text, ran_where_text, recorded_text, waits_text,
};
use squeal_text::retry_views::{GateWait, HoldWait, HostLoad, RecordedFacts, RetryReason};
use squeal_text::slow::{holds_text, slot_wait_text, slow_affected_text, slow_tier_text};
use squeal_text::views::{GroupTier, SlotWait, SlowPending, TestFileRef, TierHeader};
use squeal_text::words::{
    PATHS_NAMED, cap, duration_text, duration_text_by, excluded_files_text, excluded_projects_text,
    list_paths, plural, shell_word, test_file_text,
};
use squeal_text::zone::{Zone, clock_text, time_text, utc_time_text};

const GOLDEN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../test/contracts/status-text/text.jsonl"
);

/// The offsets Node used at a case's instants.
struct Recorded(HashMap<u64, f64>);

impl Zone for Recorded {
    fn offset_ms(&self, t: f64) -> f64 {
        *self
            .0
            .get(&t.to_bits())
            .unwrap_or_else(|| panic!("no offset recorded at {t}"))
    }
}

fn zone_of(line: &Value) -> Recorded {
    let mut offsets = HashMap::new();
    for pair in line["zone"]["offsets"].as_array().into_iter().flatten() {
        let t = number(&pair[0usize], "t").unwrap() + 0.0;
        offsets.insert(t.to_bits(), number(&pair[1usize], "offset").unwrap());
    }
    Recorded(offsets)
}

/// The generator's `{"$num": "NaN"}` back to the double JSON has no form for.
fn revive(value: Value) -> Value {
    match value {
        Value::Object(o) => {
            if o.len() == 1
                && let Some(Value::String(n)) = o.get("$num")
            {
                return Value::Real(match n.as_str() {
                    Some("NaN") => f64::NAN,
                    Some("Infinity") => f64::INFINITY,
                    Some("-Infinity") => f64::NEG_INFINITY,
                    Some("-0") => -0.0,
                    other => panic!("unknown $num {other:?}"),
                });
            }
            let mut out = Object::new();
            for (k, v) in o.iter() {
                out.insert(k.clone(), revive(v.clone()));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.into_iter().map(revive).collect()),
        other => other,
    }
}

fn s(text: impl Into<JsString>) -> Value {
    Value::String(text.into())
}

fn opt<T>(input: &Value, key: &str, read: impl Fn(&Value, &str) -> Decoded<T>) -> Option<T> {
    input.get(key).map(|v| read(v, key).unwrap())
}

fn req<T>(input: &Value, key: &str, read: impl Fn(&Value, &str) -> Decoded<T>) -> T {
    opt(input, key, read).unwrap_or_else(|| panic!("input.{key} missing"))
}

fn nullable_num(input: &Value, key: &str) -> Option<f64> {
    let v = &input[key];
    (!v.is_null()).then(|| number(v, key).unwrap())
}

fn check_value(check: &CheckId) -> Value {
    let mut o = Object::new();
    let (kind, project, path, full) = match check {
        CheckId::Test {
            project,
            test_path,
            full_name,
        } => ("test", project, test_path, Some(full_name)),
        CheckId::File { project, test_path } => ("file", project, test_path, None),
        CheckId::Setup { project, test_path } => ("setup", project, test_path, None),
    };
    o.insert("kind", s(kind));
    o.insert("project", s(project));
    o.insert("testPath", s(path));
    if let Some(full) = full {
        o.insert("fullName", s(full));
    }
    Value::Object(o)
}

/// The port's output for one case, as a JSON value.
fn run(kind: &str, i: &Value, zone: &dyn Zone) -> Value {
    let command = || req(i, "command", text);
    match kind {
        "plural" => s(plural(req(i, "count", number), i["word"].as_str().unwrap())),
        "testFileText" => s(test_file_text(&req(i, "file", TestFileRef::decode))),
        "cap" => s(cap(&req(i, "text", text), req(i, "max", number) as usize)),
        "durationText" => {
            let ms = req(i, "ms", number);
            s(match i["round"].as_str() {
                Some("floor") => duration_text_by(ms, f64::floor),
                _ => duration_text(ms),
            })
        }
        "shellWord" => s(shell_word(&req(i, "word", text))),
        "listPaths" => {
            let max = opt(i, "max", number).map_or(PATHS_NAMED, |m| m as usize);
            s(list_paths(&req(i, "paths", texts), max))
        }
        "excludedProjectsText" => {
            let out = excluded_projects_text(&req(i, "entries", texts));
            let mut o = Object::new();
            o.insert("text", s(out.text));
            o.insert("plural", Value::Bool(out.plural));
            Value::Object(o)
        }
        "excludedFilesText" => s(excluded_files_text(&req(i, "globs", texts))),
        "timeText" => s(time_text(req(i, "at", number), zone)),
        "utcTimeText" => s(utc_time_text(req(i, "at", number))),
        "clockText" => s(clock_text(req(i, "at", number), zone)),
        "formatCheck" => s(format_check(&req(i, "check", CheckId::decode))),
        "parseCheck" => parse_check(&req(i, "name", text)).map_or(Value::Null, |c| check_value(&c)),
        "slowTierText" => {
            let header = req(i, "header", TierHeader::decode);
            slow_tier_text(&header, &command(), zone).map_or(Value::Null, s)
        }
        "slowAffectedText" => {
            let slow = opt(i, "slow", SlowPending::decode);
            s(slow_affected_text(slow.as_ref(), &command()))
        }
        "groupTierLines" => {
            let header = req(i, "header", TierHeader::decode);
            let only = opt(i, "only", texts);
            let lines = group_tier_lines(&header, &command(), only.as_deref(), zone);
            Value::Array(lines.into_iter().map(s).collect())
        }
        "slotWaitText" => s(slot_wait_text(
            &req(i, "slot", text),
            req(i, "why", SlotWait::decode),
        )),
        "holdsText" => s(holds_text(opt(i, "maxHolds", number))),
        "followedGroupsText" => s(followed_groups_text(&req(i, "after", texts))),
        "groupWhenText" => s(group_when_text(&req(i, "group", GroupTier::decode))),
        "groupRunText" => s(group_run_text(
            &req(i, "group", GroupTier::decode),
            &command(),
            req(i, "open", number),
        )),
        "requestedOf" => Value::Real(requested_of(&req(i, "group", GroupTier::decode))),
        "loadText" => s(load_text(&req(i, "load", HostLoad::decode))),
        "loadPerCpuText" => s(load_per_cpu_text(nullable_num(i, "loadPerCpu"))),
        "busyLoad" => Value::Bool(busy_load(nullable_num(i, "loadPerCpu"))),
        "agoText" => s(ago_text(req(i, "ms", number))),
        "ranWhereText" => s(ran_where_text(
            &req(i, "remote", text),
            i["label"].as_str().unwrap(),
        )),
        "waitsText" => s(waits_text(
            req(i, "reason", RetryReason::decode),
            &req(i, "load", HostLoad::decode),
            opt(i, "gate", GateWait::decode).as_ref(),
        )),
        "holdText" => s(hold_text(
            &req(i, "wait", HoldWait::decode),
            &command(),
            zone,
        )),
        "recordedText" => {
            let words = &i["words"];
            let words = RetryCommandWords {
                command: req(words, "command", text),
                path: req(words, "path", text),
            };
            s(recorded_text(
                &req(i, "facts", RecordedFacts::decode),
                &req(i, "here", text),
                req(i, "now", number),
                &words,
            ))
        }
        "constant" => match i["name"].as_str() {
            Some("RECORDED_UNKNOWN_TEXT") => s(RECORDED_UNKNOWN_TEXT),
            other => panic!("no constant {other:?}"),
        },
        other => panic!("no port for kind {other}"),
    }
}

#[test]
fn every_golden_line_is_reproduced() {
    let golden = std::fs::read_to_string(GOLDEN).expect("the golden file");
    let mut lines = golden.lines();
    let header = squeal_json::parse(lines.next().expect("a header")).unwrap();
    assert_eq!(header["contract"].as_str(), Some("status-text"));
    let mut failures = Vec::new();
    let mut count = 0;
    for line in lines {
        let case = squeal_json::parse(line).unwrap();
        let kind = case["kind"].as_str().unwrap().to_owned();
        // `squeal-states`' `standing_groups.rs` replays these through `group_id_in`.
        if kind == "groupId" {
            continue;
        }
        let name = case["name"].to_owned();
        let input = revive(case["input"].clone());
        let zone = zone_of(&case);
        let actual = std::panic::catch_unwind(|| run(&kind, &input, &zone));
        let expected = squeal_json::to_string(&case["output"]);
        match actual {
            Ok(value) if squeal_json::to_string(&value) == expected => {}
            Ok(value) => failures.push(format!(
                "{kind} {name:?}\n  expected {expected}\n  actual   {}",
                squeal_json::to_string(&value)
            )),
            Err(_) => failures.push(format!("{kind} {name:?}: panicked")),
        }
        count += 1;
    }
    assert!(count > 400, "only {count} cases");
    assert!(
        failures.is_empty(),
        "{} of {count} cases differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
