//! Files whose standings read alike share a group (`groupId`, `widest`,
//! `src/core/status/standing-groups.ts`).

use squeal_json::{JsString, Object, Value};

use crate::js::{join, kind, less, num, text};

/// `groupId(standing)`: the line a standing reads in, as JavaScript text, so two reasons apart
/// only in a lone surrogate read in two lines.
pub fn group_id(s: &Object) -> JsString {
    let field = |key: &str| text(s.get(key));
    match kind(s) {
        "running" => running_id(s),
        "queued" => queued_id(s),
        "unlisted" => words(&["unlisted".into(), yield_id(s.get("yields"))]),
        "claim" => words(&["claim".into(), field("worktree")]),
        "remote-unbound" => words(&["remote-unbound".into(), field("reason")]),
        "stale" => words(&["stale".into(), field("verdict"), field("lookupOnly")]),
        k @ ("timed-out" | "no-result" | "runner") => words(&[k.into(), field("reason")]),
        "retry" => words(&[
            "retry".into(),
            field("reason"),
            field("noResult"),
            field("runningSince"),
            field("elsewhere"),
        ]),
        k => k.into(),
    }
}

/// The parts of a template, a space between each.
fn words(parts: &[JsString]) -> JsString {
    join(parts, " ")
}

/// A Rust value's text, as a template writes a boolean.
fn plain(value: impl ToString) -> JsString {
    value.to_string().as_str().into()
}

/// `value ?? fallback` as a template's text.
fn or(value: Option<&Value>, fallback: &str) -> JsString {
    match value {
        None | Some(Value::Null) => fallback.into(),
        v => text(v),
    }
}

/// `runningId`: an overrunning file or a run waiting for CPU reads apart.
fn running_id(s: &Object) -> JsString {
    let files = s.get("files").filter(|f| !f.is_null());
    let many = files.map_or(1.0, |f| num(f).unwrap_or(f64::NAN)) > 1.0;
    let setup = s.get("setup").and_then(|v| v.get("file"));
    let overrun = s.get("overrun").and_then(|v| v.get("path"));
    let pool = s.get("pool").and_then(|v| v.get("since"));
    words(&[
        "running".into(),
        text(s.get("lane")),
        plain(many),
        or(setup, ""),
        batch_id(s.get("batch")),
        or(overrun, "-"),
        or(pool, "-"),
    ])
}

fn queued_id(s: &Object) -> JsString {
    let pool = s.get("pool").and_then(|v| v.get("since"));
    words(&[
        "queued".into(),
        text(s.get("lane")),
        plain(s.get("behind").is_some_and(Value::is_null)),
        plain(s.get("promoted") == Some(&Value::Bool(true))),
        yield_id(s.get("yields")),
        or(s.get("quietUntil"), "-"),
        plain(s.get("quietCatchUp") == Some(&Value::Bool(true))),
        batch_id(s.get("batch")),
        or(pool, "-"),
    ])
}

/// `batchId`: files of two batches never share a line.
fn batch_id(batch: Option<&Value>) -> JsString {
    let Some(batch) = batch else {
        return "-".into();
    };
    let end = match batch.get("estimatedEnd") {
        Some(Value::Null) => "-".to_owned(),
        end => time_text(end.and_then(num).unwrap_or(f64::NAN)),
    };
    let place = join(&[text(batch.get("position")), text(batch.get("of"))], "/");
    words(&[
        "batch".into(),
        place,
        text(batch.get("files")),
        end.as_str().into(),
    ])
}

/// `yieldId`: a yield as its line words it.
fn yield_id(tier: Option<&Value>) -> JsString {
    let Some(tier) = tier else {
        return "-".into();
    };
    match tier.get("kind").and_then(Value::as_str) {
        Some("remainder") => {
            let ms = tier.get("remainderMs").and_then(num).unwrap_or(f64::NAN);
            // `Math.max(0, Math.round(remainderMs / 1_000))`.
            let seconds = (ms / 1000.0 + 0.5).floor();
            let seconds = if seconds.is_nan() {
                seconds
            } else {
                seconds.max(0.0)
            };
            words(&[
                "remainder".into(),
                squeal_json::number(seconds).as_str().into(),
            ])
        }
        Some("overrun") => words(&[
            "overrun".into(),
            time_text(tier.get("yieldsAt").and_then(num).unwrap_or(f64::NAN))
                .as_str()
                .into(),
        ]),
        _ => text(tier.get("kind")),
    }
}

/// `timeText(at)`: `HH:MM:SS`. TypeScript reads the host's zone; a line's identity reads the
/// same in UTC, as two moments share a local clock text exactly when they share a UTC one, but
/// across a change of the zone's offset.
fn time_text(at: f64) -> String {
    // `new Date(at)` is invalid past 8.64e15 ms, and for `NaN`.
    if !at.is_finite() || at.abs() > 8.64e15 {
        return "NaN:NaN:NaN".to_owned();
    }
    // `TimeClip` drops a fraction of a millisecond toward zero.
    let seconds = (at.trunc() / 1000.0).floor() as i64;
    let day = seconds.rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", day / 3600, day % 3600 / 60, day % 60)
}

/// `widest(a, b)`: of two standings of one group, the earliest start or the latest bound.
pub fn widest(a: Object, b: Object) -> Object {
    let at = |o: &Object, key: &str| o.get(key).cloned().unwrap_or(Value::Null);
    match (kind(&a), kind(&b)) {
        ("running", "running") => {
            let (since_a, since_b) = (at(&a, "since"), at(&b, "since"));
            if since_a.is_null() || (!since_b.is_null() && less(&since_b, &since_a)) {
                b
            } else {
                a
            }
        }
        ("queued", "queued") => {
            let (behind_a, behind_b) = (at(&a, "behind"), at(&b, "behind"));
            if !behind_a.is_null() && !behind_b.is_null() && less(&behind_b, &behind_a) {
                b
            } else {
                a
            }
        }
        ("claim", "claim") => {
            let (until_a, until_b) = (at(&a, "until"), at(&b, "until"));
            if until_a.is_null() || (!until_b.is_null() && less(&until_a, &until_b)) {
                b
            } else {
                a
            }
        }
        _ => a,
    }
}
