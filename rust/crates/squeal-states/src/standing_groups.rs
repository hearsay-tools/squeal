//! Files whose standings read alike share a group (`groupId`, `widest`,
//! `src/core/status/standing-groups.ts`).

use squeal_json::{JsString, Object, Value};
use squeal_text::zone::{Local, Zone, time_text};

use crate::js::{join, kind, less, num, text};

/// `groupId(standing)`: the line a standing reads in, as JavaScript text, so two reasons apart
/// only in a lone surrogate read in two lines. Its clock texts read the host's zone, as
/// TypeScript's `timeText` does (row 032-17).
pub fn group_id(s: &Object) -> JsString {
    group_id_in(s, &Local)
}

/// [`group_id`] with its clock texts in `zone`.
pub fn group_id_in(s: &Object, zone: &dyn Zone) -> JsString {
    let field = |key: &str| text(s.get(key));
    match kind(s) {
        "running" => running_id(s, zone),
        "queued" => queued_id(s, zone),
        "unlisted" => words(&["unlisted".into(), yield_id(s.get("yields"), zone)]),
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
fn running_id(s: &Object, zone: &dyn Zone) -> JsString {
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
        batch_id(s.get("batch"), zone),
        or(overrun, "-"),
        or(pool, "-"),
    ])
}

fn queued_id(s: &Object, zone: &dyn Zone) -> JsString {
    let pool = s.get("pool").and_then(|v| v.get("since"));
    words(&[
        "queued".into(),
        text(s.get("lane")),
        plain(s.get("behind").is_some_and(Value::is_null)),
        plain(s.get("promoted") == Some(&Value::Bool(true))),
        yield_id(s.get("yields"), zone),
        or(s.get("quietUntil"), "-"),
        plain(s.get("quietCatchUp") == Some(&Value::Bool(true))),
        batch_id(s.get("batch"), zone),
        or(pool, "-"),
    ])
}

/// `batchId`: files of two batches never share a line.
fn batch_id(batch: Option<&Value>, zone: &dyn Zone) -> JsString {
    let Some(batch) = batch else {
        return "-".into();
    };
    let end = match batch.get("estimatedEnd") {
        Some(Value::Null) => "-".to_owned(),
        end => time_text(end.and_then(num).unwrap_or(f64::NAN), zone),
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
fn yield_id(tier: Option<&Value>, zone: &dyn Zone) -> JsString {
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
            time_text(tier.get("yieldsAt").and_then(num).unwrap_or(f64::NAN), zone)
                .as_str()
                .into(),
        ]),
        _ => text(tier.get("kind")),
    }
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

#[cfg(test)]
mod tests {
    //! Row 032-17: `groupId` under a zone, against `test/contracts/status-text/text.jsonl`.

    use std::collections::HashMap;

    use squeal_json::{JsString, Value};
    use squeal_text::zone::{UTC, Zone};

    use super::group_id_in;

    const GOLDEN: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/contracts/status-text/text.jsonl"
    );

    /// The offsets Node used at a case's instants; any other instant fails.
    struct Recorded(HashMap<u64, f64>);

    impl Zone for Recorded {
        fn offset_ms(&self, t: f64) -> f64 {
            let found = self.0.get(&(t + 0.0).to_bits());
            *found.unwrap_or_else(|| panic!("no offset recorded at {t}"))
        }
    }

    fn real(v: &Value) -> f64 {
        match v {
            Value::Int(n) => *n as f64,
            Value::Real(x) => *x,
            other => panic!("not a number: {other:?}"),
        }
    }

    /// Each `groupId` case: its name, standing, zone and TypeScript's id.
    fn cases() -> Vec<(String, Value, Recorded, JsString)> {
        let golden = std::fs::read_to_string(GOLDEN).unwrap();
        golden
            .lines()
            .map(|line| squeal_json::parse(line).unwrap())
            .filter(|case| case["kind"].as_str() == Some("groupId"))
            .map(|case| {
                let offsets = case["zone"]["offsets"].as_array().unwrap();
                let zone = offsets
                    .iter()
                    .map(|p| ((real(&p[0usize]) + 0.0).to_bits(), real(&p[1usize])))
                    .collect();
                let name = case["name"].as_str().unwrap().to_owned();
                let id = case["output"].as_js_str().unwrap().clone();
                (name, case["input"]["standing"].clone(), Recorded(zone), id)
            })
            .collect()
    }

    fn id_of(cases: &[(String, Value, Recorded, JsString)], name: &str) -> JsString {
        let (_, _, _, id) = cases.iter().find(|c| c.0 == name).unwrap();
        id.clone()
    }

    #[test]
    fn group_ids_read_the_zone_as_typescript_does() {
        let cases = cases();
        assert_eq!(cases.len(), 12);
        for (name, standing, zone, id) in &cases {
            let ours = group_id_in(standing.as_object().unwrap(), zone);
            assert_eq!(&ours, id, "{name}");
        }
        // In Warsaw the fall-back pair shares a line and the noon pair does not.
        for kind in ["queued", "overrun"] {
            let id = |which: &str| id_of(&cases, &format!("{kind}, {which}"));
            assert_eq!(id("fall back, first 02:30"), id("fall back, second 02:30"));
            assert_ne!(
                id("the day before the change at noon UTC"),
                id("the day after the change at noon UTC")
            );
        }
    }

    #[test]
    fn in_utc_the_same_pairs_group_the_other_way() {
        let cases = cases();
        let utc = |name: &str| {
            let (_, standing, _, _) = cases.iter().find(|c| c.0 == name).unwrap();
            group_id_in(standing.as_object().unwrap(), &UTC)
        };
        assert_ne!(
            utc("queued, fall back, first 02:30"),
            utc("queued, fall back, second 02:30")
        );
        assert_eq!(
            utc("queued, the day before the change at noon UTC"),
            utc("queued, the day after the change at noon UTC")
        );
    }
}
