//! Row 032-19: every line of `test/contracts/status-work/work.jsonl` reproduced.
//!
//! Each line names a TypeScript function (`kind`), its input and its output, or what it threw
//! (`{"throws": ...}`). The input decodes into the crate's views, as a snapshot value would, and
//! the port's output, written as `JSON.stringify` text, must equal the line's byte for byte. A
//! case with a `zone` reads the offsets Node used at the input's numbers; any other instant, or
//! a clock read in a case without a zone, fails. A kind with no port fails.

use std::collections::HashMap;

use squeal_json::{JsString, Object, Value};
use squeal_text::daemon::{
    DEATH_CAUSE, Daemon, Death, InvalidTime, Short, Stop, Stopping, age_text, death_text,
    hold_across_edits_text, late_heartbeat_detail, short_text, start_stopped_text, stop_of,
    stopping_next, stopping_state, stopping_text, until_start_text,
};
use squeal_text::decode::{Decoded, Fields, number, one_of, only_true, text, texts};
use squeal_text::work::feed_late::delays_lines;
use squeal_text::work::focused::focused_lines;
use squeal_text::work::focused_views::{SourceLocation, TestFileFrame};
use squeal_text::work::header::no_results_text;
use squeal_text::work::holds::{hold_lines, on_hold_text};
use squeal_text::work::next_step::{NextStep, Step, batch_text, next_step, remainder_seconds};
use squeal_text::work::next_step_text::{fill, from_base, reason_words, step_command, step_text};
use squeal_text::work::outstanding::{OutstandingOptions, outstanding_lines, start_text};
use squeal_text::work::phase_files::phase_lines;
use squeal_text::work::slot_holders::{slot_holders_text, slow_slot_lines};
use squeal_text::work::standing::{BatchPlace, FileOverrun, LastYield, Standing, WaitedRun};
use squeal_text::work::test_frame::at_text;
use squeal_text::work::tier_text::{
    kept_yield_text, lane_text, no_kept_yield_text, overrun_text, run_text, waited_run_text,
};
use squeal_text::work::views::{HeldSlot, Hold, WorkSnapshot};
use squeal_text::zone::Zone;
use squeal_zone::iso::iso_string;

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

/// A number as the generator writes it: `{"$num": ...}` where JSON has no form.
fn n(x: f64) -> Value {
    let special = if x.is_nan() {
        "NaN"
    } else if x == f64::INFINITY {
        "Infinity"
    } else if x == f64::NEG_INFINITY {
        "-Infinity"
    } else if x == 0.0 && x.is_sign_negative() {
        "-0"
    } else {
        return Value::Real(x);
    };
    let mut o = Object::new();
    o.insert("$num", s(special));
    Value::Object(o)
}

fn lines(items: Vec<JsString>) -> Value {
    Value::Array(items.into_iter().map(s).collect())
}

/// What TypeScript's throw records.
fn thrown(e: InvalidTime) -> Value {
    let mut o = Object::new();
    o.insert("throws", s(e.to_string()));
    Value::Object(o)
}

fn or_thrown(r: Result<Value, InvalidTime>) -> Value {
    r.unwrap_or_else(thrown)
}

fn opt<T>(input: &Value, key: &str, read: impl Fn(&Value, &str) -> Decoded<T>) -> Option<T> {
    input.get(key).map(|v| read(v, key).unwrap())
}

fn req<T>(input: &Value, key: &str, read: impl Fn(&Value, &str) -> Decoded<T>) -> T {
    opt(input, key, read).unwrap_or_else(|| panic!("input.{key} missing"))
}

/// A field the golden holds as a value or `null`; missing fails.
fn nullable<T>(input: &Value, key: &str, read: impl Fn(&Value, &str) -> Decoded<T>) -> Option<T> {
    let v = input
        .get(key)
        .unwrap_or_else(|| panic!("input.{key} missing"));
    (!v.is_null()).then(|| read(v, key).unwrap())
}

fn bool_of(input: &Value, key: &str) -> bool {
    req(input, key, squeal_text::decode::boolean)
}

/// A `Step` as TypeScript holds it, strictly: the `text` of a test input is leaked to the
/// `'static` the port's step texts are.
fn decode_step(value: &Value, what: &str) -> Decoded<Step> {
    let f = Fields::of(value, what)?;
    let leak = |t: JsString| -> &'static str { Box::leak(t.to_string().into_boxed_str()) };
    let kinds = [("retry", 0), ("command", 1), ("shell", 2), ("none", 3)];
    Ok(match f.req("kind", |v, w| one_of(v, w, &kinds))? {
        0 => Step::Retry {
            again: f.opt("again", only_true)?.is_some(),
            note: f
                .opt("note", text)?
                .map_or(String::new(), |t| t.to_string()),
            all: f.opt("all", number)?,
        },
        1 => Step::Command {
            args: f.req("args", text)?,
            text: leak(f.req("text", text)?),
            said: f.opt("said", only_true)?.is_some(),
        },
        2 => Step::Shell {
            command: f.req("command", text)?,
            text: leak(f.req("text", text)?),
        },
        _ => Step::None {
            text: leak(f.req("text", text)?),
        },
    })
}

/// `Step` as `JSON.stringify` writes TypeScript's object, its keys in TypeScript's order.
fn step_value(step: &Step) -> Value {
    let mut o = Object::new();
    match step {
        Step::Retry { again, note, all } => {
            o.insert("kind", s("retry"));
            if *again {
                o.insert("again", Value::Bool(true));
            }
            if !note.is_empty() {
                o.insert("note", s(note.as_str()));
            }
            if let Some(all) = all {
                o.insert("all", n(*all));
            }
        }
        Step::Command { args, text, said } => {
            o.insert("kind", s("command"));
            o.insert("args", s(args));
            o.insert("text", s(*text));
            if *said {
                o.insert("said", Value::Bool(true));
            }
        }
        Step::Shell { command, text } => {
            o.insert("kind", s("shell"));
            o.insert("command", s(command));
            o.insert("text", s(*text));
        }
        Step::None { text } => {
            o.insert("kind", s("none"));
            o.insert("text", s(*text));
        }
    }
    Value::Object(o)
}

fn next_value(next: &NextStep) -> Value {
    let mut o = Object::new();
    o.insert("reason", s(&next.reason));
    o.insert("short", s(&next.short));
    o.insert("step", step_value(&next.step));
    Value::Object(o)
}

fn stop_value(stop: Option<Stop>) -> Value {
    match stop {
        None => Value::Null,
        Some(Stop::UntilStart) => s("until-start"),
        Some(Stop::UntilEdit) => s("until-edit"),
    }
}

fn snapshot(i: &Value) -> WorkSnapshot {
    req(i, "snapshot", WorkSnapshot::decode)
}

fn options(i: &Value) -> OutstandingOptions {
    let Some(o) = i.get("options") else {
        return OutstandingOptions::default();
    };
    let flag = |key| opt(o, key, squeal_text::decode::boolean) == Some(true);
    OutstandingOptions {
        all: flag("all"),
        base: opt(o, "base", text),
        locked: flag("locked"),
    }
}

/// The port's output for one case, as a JSON value.
fn run(kind: &str, i: &Value, zone: &dyn Zone) -> Value {
    let command = || req(i, "command", text);
    let paths = || req(i, "paths", texts);
    match kind {
        "toISOString" => or_thrown(iso_string(req(i, "ms", number)).map(s)),
        "ageText" => s(age_text(req(i, "ms", number))),
        "untilStartText" => s(until_start_text(&command())),
        "holdAcrossEditsText" => s(hold_across_edits_text(&command())),
        "lateHeartbeatDetail" => or_thrown(
            late_heartbeat_detail(req(i, "ageMs", number), nullable(i, "since", number)).map(s),
        ),
        "startStoppedText" => or_thrown(start_stopped_text(nullable(i, "since", number)).map(s)),
        "deathText" => s(death_text(&req(i, "died", Death::decode))),
        "constant" => match i["name"].as_str() {
            Some("DEATH_CAUSE") => s(DEATH_CAUSE),
            other => panic!("no constant {other:?}"),
        },
        "stoppingState" => {
            let age = opt(i, "age", text).map(|a| a.to_string());
            or_thrown(stopping_state(&req(i, "stopping", Stopping::decode), age.as_deref()).map(s))
        }
        "stoppingNext" => s(stopping_next(
            &req(i, "stopping", Stopping::decode),
            &command(),
        )),
        "stoppingText" => {
            let age = opt(i, "age", text).map(|a| a.to_string());
            or_thrown(
                stopping_text(
                    &req(i, "stopping", Stopping::decode),
                    &command(),
                    age.as_deref(),
                )
                .map(s),
            )
        }
        "shortText" => or_thrown(short_text(&req(i, "short", Short::decode), &command()).map(s)),
        "stopOf" => stop_value(stop_of(opt(i, "live", Daemon::decode).as_ref())),
        "nextStep" => or_thrown(
            next_step(
                &req(i, "standing", Standing::decode),
                bool_of(i, "named"),
                zone,
            )
            .map(|next| next_value(&next)),
        ),
        "stepText" => s(step_text(
            &req(i, "step", decode_step),
            &paths(),
            &command(),
        )),
        "stepCommand" => {
            step_command(&req(i, "step", decode_step), &paths(), &command()).map_or(Value::Null, s)
        }
        "reasonWords" => {
            let next = next_step(&req(i, "standing", Standing::decode), false, zone).unwrap();
            s(reason_words(&next, &paths(), &command()))
        }
        "fill" => s(fill(
            &req(i, "text", text),
            nullable(i, "cmd", text).as_ref(),
            &command(),
            &req(i, "it", text).to_string(),
        )),
        "fromBase" => s(from_base(
            opt(i, "base", text).as_ref(),
            &req(i, "path", text),
        )),
        "laneText" => s(lane_text(&req(i, "lane", text))),
        "runText" => s(run_text(
            &req(i, "lane", text),
            nullable(i, "since", number),
            opt(i, "files", number),
            opt(i, "ended", number),
            zone,
        )),
        "waitedRunText" => s(waited_run_text(&req(i, "run", WaitedRun::decode), zone)),
        "keptYieldText" => s(kept_yield_text(&req(i, "last", LastYield::decode), zone)),
        "noKeptYieldText" => s(no_kept_yield_text(req(i, "since", number), zone)),
        "overrunText" => s(overrun_text(&req(i, "overrun", FileOverrun::decode), zone)),
        "batchText" => s(batch_text(
            opt(i, "batch", BatchPlace::decode).as_ref(),
            zone,
        )),
        "remainderSeconds" => n(remainder_seconds(req(i, "ms", number))),
        "slotHoldersText" => s(slot_holders_text(&req(i, "slot", HeldSlot::decode))),
        "onHoldText" => s(on_hold_text(&req(i, "hold", Hold::decode))),
        "startText" => or_thrown(
            start_text(&req(i, "daemon", Daemon::decode), bool_of(i, "locked"))
                .map(|t| t.map_or(Value::Null, s)),
        ),
        "holdLines" => {
            let holds = opt(i, "holds", |v, w| {
                squeal_text::decode::list(v, w, Hold::decode)
            });
            lines(hold_lines(holds.as_deref(), &command(), zone))
        }
        "delaysLines" => lines(delays_lines(&snapshot(i), &command())),
        "noResultsText" => s(no_results_text(&command())),
        "atText" => s(at_text(
            &req(i, "location", SourceLocation::decode),
            opt(i, "frame", TestFileFrame::decode).as_ref(),
        )),
        "focusedLines" => lines(focused_lines(&snapshot(i), bool_of(i, "full"), zone)),
        "slowSlotLines" => lines(slow_slot_lines(&snapshot(i))),
        "phaseLines" => lines(phase_lines(&snapshot(i))),
        "outstandingLines" => or_thrown(
            outstanding_lines(
                &snapshot(i),
                req(i, "now", number),
                &command(),
                &options(i),
                zone,
            )
            .map(lines),
        ),
        other => panic!("no port for kind {other}"),
    }
}

#[test]
fn every_golden_line_is_reproduced() {
    let golden = std::fs::read_to_string(GOLDEN).expect("the golden file");
    let mut lines = golden.lines();
    let header = squeal_json::parse(lines.next().expect("a header")).unwrap();
    assert_eq!(header["contract"].as_str(), Some("status-work"));
    let mut failures = Vec::new();
    let mut count = 0;
    for line in lines {
        let case = squeal_json::parse(line).unwrap();
        let kind = case["kind"].as_str().unwrap().to_owned();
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
    assert!(count >= 500, "only {count} cases");
    assert!(
        failures.is_empty(),
        "{} of {count} cases differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
