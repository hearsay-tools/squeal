//! The port's output for one `status-work` case: its input's fields read strictly through
//! [`Fields`], so a missing argument or one of the wrong type is an error naming `input.<key>`.

use squeal_json::{JsString, Object, Value};
use squeal_text::daemon::{
    DEATH_CAUSE, Daemon, Death, InvalidTime, Short, Stop, Stopping, age_text, death_text,
    hold_across_edits_text, late_heartbeat_detail, short_text, start_stopped_text, stop_of,
    stopping_next, stopping_state, stopping_text, until_start_text,
};
use squeal_text::decode::{
    DecodeError, Decoded, Fields, boolean, list, number, one_of, only_true, text, texts,
};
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

fn snapshot(i: &Fields) -> Decoded<WorkSnapshot> {
    i.req("snapshot", WorkSnapshot::decode)
}

/// `options?: {all?, base?, locked?}`: missing is the defaults; present, it is an object.
fn options(i: &Fields) -> Decoded<OutstandingOptions> {
    let Some(options) = i.opt("options", |v, _| Ok(v.clone()))? else {
        return Ok(OutstandingOptions::default());
    };
    let o = Fields::of(&options, "input.options")?;
    let flag = |key| Ok::<_, DecodeError>(o.opt(key, boolean)? == Some(true));
    Ok(OutstandingOptions {
        all: flag("all")?,
        base: o.opt("base", text)?,
        locked: flag("locked")?,
        // TypeScript has no such option.
        remote_lost: false,
    })
}

/// The port's output for one case, as a JSON value.
pub fn run(kind: &str, i: &Fields, zone: &dyn Zone) -> Decoded<Value> {
    let command = || i.req("command", text);
    let paths = || i.req("paths", texts);
    Ok(match kind {
        "toISOString" => or_thrown(iso_string(i.req("ms", number)?).map(s)),
        "ageText" => s(age_text(i.req("ms", number)?)),
        "untilStartText" => s(until_start_text(&command()?)),
        "holdAcrossEditsText" => s(hold_across_edits_text(&command()?)),
        "lateHeartbeatDetail" => or_thrown(
            late_heartbeat_detail(i.req("ageMs", number)?, i.nullable("since", number)?).map(s),
        ),
        "startStoppedText" => or_thrown(start_stopped_text(i.nullable("since", number)?).map(s)),
        "deathText" => s(death_text(&i.req("died", Death::decode)?)),
        "constant" => match i.req("name", text)?.as_str() {
            Some("DEATH_CAUSE") => s(DEATH_CAUSE),
            other => panic!("no constant {other:?}"),
        },
        "stoppingState" => {
            let age = i.opt("age", text)?.map(|a| a.to_string());
            or_thrown(stopping_state(&i.req("stopping", Stopping::decode)?, age.as_deref()).map(s))
        }
        "stoppingNext" => s(stopping_next(
            &i.req("stopping", Stopping::decode)?,
            &command()?,
        )),
        "stoppingText" => {
            let age = i.opt("age", text)?.map(|a| a.to_string());
            or_thrown(
                stopping_text(
                    &i.req("stopping", Stopping::decode)?,
                    &command()?,
                    age.as_deref(),
                )
                .map(s),
            )
        }
        "shortText" => or_thrown(short_text(&i.req("short", Short::decode)?, &command()?).map(s)),
        "stopOf" => stop_value(stop_of(i.opt("live", Daemon::decode)?.as_ref())),
        "nextStep" => or_thrown(
            next_step(
                &i.req("standing", Standing::decode)?,
                i.req("named", boolean)?,
                zone,
            )
            .map(|next| next_value(&next)),
        ),
        "stepText" => s(step_text(
            &i.req("step", decode_step)?,
            &paths()?,
            &command()?,
        )),
        "stepCommand" => step_command(&i.req("step", decode_step)?, &paths()?, &command()?)
            .map_or(Value::Null, s),
        "reasonWords" => {
            let next = next_step(&i.req("standing", Standing::decode)?, false, zone).unwrap();
            s(reason_words(&next, &paths()?, &command()?))
        }
        "fill" => s(fill(
            &i.req("text", text)?,
            i.nullable("cmd", text)?.as_ref(),
            &command()?,
            &i.req("it", text)?.to_string(),
        )),
        "fromBase" => s(from_base(
            i.opt("base", text)?.as_ref(),
            &i.req("path", text)?,
        )),
        "laneText" => s(lane_text(&i.req("lane", text)?)),
        "runText" => s(run_text(
            &i.req("lane", text)?,
            i.nullable("since", number)?,
            i.opt("files", number)?,
            i.opt("ended", number)?,
            zone,
        )),
        "waitedRunText" => s(waited_run_text(&i.req("run", WaitedRun::decode)?, zone)),
        "keptYieldText" => s(kept_yield_text(&i.req("last", LastYield::decode)?, zone)),
        "noKeptYieldText" => s(no_kept_yield_text(i.req("since", number)?, zone)),
        "overrunText" => s(overrun_text(&i.req("overrun", FileOverrun::decode)?, zone)),
        "batchText" => s(batch_text(
            i.opt("batch", BatchPlace::decode)?.as_ref(),
            zone,
        )),
        "remainderSeconds" => n(remainder_seconds(i.req("ms", number)?)),
        "slotHoldersText" => s(slot_holders_text(&i.req("slot", HeldSlot::decode)?)),
        "onHoldText" => s(on_hold_text(&i.req("hold", Hold::decode)?)),
        "startText" => or_thrown(
            start_text(&i.req("daemon", Daemon::decode)?, i.req("locked", boolean)?)
                .map(|t| t.map_or(Value::Null, s)),
        ),
        "holdLines" => {
            let holds = i.opt("holds", |v, w| list(v, w, Hold::decode))?;
            lines(hold_lines(holds.as_deref(), &command()?, zone))
        }
        "delaysLines" => lines(delays_lines(&snapshot(i)?, &command()?)),
        "noResultsText" => s(no_results_text(&command()?)),
        "atText" => s(at_text(
            &i.req("location", SourceLocation::decode)?,
            i.opt("frame", TestFileFrame::decode)?.as_ref(),
        )),
        "focusedLines" => lines(focused_lines(&snapshot(i)?, i.req("full", boolean)?, zone)),
        "slowSlotLines" => lines(slow_slot_lines(&snapshot(i)?)),
        "phaseLines" => lines(phase_lines(&snapshot(i)?)),
        "outstandingLines" => or_thrown(
            outstanding_lines(
                &snapshot(i)?,
                i.req("now", number)?,
                &command()?,
                &options(i)?,
                zone,
            )
            .map(lines),
        ),
        other => panic!("no port for kind {other}"),
    })
}
