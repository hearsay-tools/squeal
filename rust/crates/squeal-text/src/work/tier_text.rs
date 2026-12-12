//! `src/core/status/tier-text.ts`: how a line words a run in flight, its lane's last yield and a
//! file that overruns its usual time.

use squeal_json::JsString;

use crate::js;
use crate::js::{js_floor, js_max, js_round, num, to_fixed};
use crate::words::{duration_text, duration_text_by};
use crate::work::standing::{FileOverrun, LaneWaits, LastYield, WaitedRun, YieldTo};
use crate::zone::{Zone, time_text};

/// `SLOW_LANE_PREFIX` (`src/core/types/runner.ts`).
pub const SLOW_LANE_PREFIX: &str = "slow:";
/// `GROUP_LANE_PREFIX` (`src/core/types/scheduler.ts`).
pub const GROUP_LANE_PREFIX: &str = "group:";
/// `YIELD_REMAINDER_MS` (`src/core/scheduler/decide-yields.ts`).
pub const YIELD_REMAINDER_MS: f64 = 30_000.0;

fn starts_with(lane: &JsString, prefix: &str) -> bool {
    let p: Vec<u16> = prefix.encode_utf16().collect();
    lane.units().take(p.len()).eq(p.iter().copied())
}

/// `isSlowLane(lane)`.
pub fn is_slow_lane(lane: &JsString) -> bool {
    starts_with(lane, SLOW_LANE_PREFIX)
}

/// `isGroupLane(lane)`: the default `slow` group's lane or a configured group's.
pub fn is_group_lane(lane: &JsString) -> bool {
    is_slow_lane(lane) || starts_with(lane, GROUP_LANE_PREFIX)
}

/// `laneGroup(lane)`: `slow`, `tests`, or a configured group's name (up to its first `:`).
pub fn lane_group(lane: &JsString) -> JsString {
    if is_slow_lane(lane) {
        return "slow".into();
    }
    if !starts_with(lane, GROUP_LANE_PREFIX) {
        return "tests".into();
    }
    let start = GROUP_LANE_PREFIX.len();
    let rest = lane.slice(start, lane.len_utf16());
    let end = rest.units().position(|u| u == u16::from(b':'));
    match end {
        None => rest,
        Some(end) => rest.slice(0, end),
    }
}

/// `laneText(lane)`: `vitest`, `slow vitest`, `e2e vitest`, or the group alone.
pub fn lane_text(lane: &JsString) -> JsString {
    let len = lane.len_utf16();
    if starts_with(lane, GROUP_LANE_PREFIX) {
        let group = lane_group(lane);
        // `lane.slice(prefix + group + 1)`: past the end is empty.
        let from = (GROUP_LANE_PREFIX.len() + group.len_utf16() + 1).min(len);
        let runner = lane.slice(from, len);
        return if runner.is_empty() {
            group
        } else {
            js![group, " ", runner]
        };
    }
    if !is_slow_lane(lane) {
        return lane.clone();
    }
    let runner = lane.slice(SLOW_LANE_PREFIX.len(), len);
    if runner.is_empty() {
        "slow".into()
    } else {
        js!["slow ", runner]
    }
}

/// `runText(lane, since, files, ended)`: a several-file tier with its ended count, or a run of
/// its own.
pub fn run_text(
    lane: &JsString,
    since: Option<f64>,
    files: Option<f64>,
    ended: Option<f64>,
    zone: &dyn Zone,
) -> JsString {
    let at = since.map_or(String::new(), |t| format!(" since {}", time_text(t, zone)));
    match files {
        // `files === undefined || files <= 1` is the run of its own; `NaN` is neither.
        Some(n) if n > 1.0 || n.is_nan() => {
            let count = ended.map_or(String::new(), |e| format!(", {} of them ended", num(e)));
            js![
                "in the ",
                lane_text(lane),
                " tier of ",
                num(n),
                " test files running",
                at,
                count
            ]
        }
        _ => js!["running", at, " in the ", lane_text(lane), " lane"],
    }
}

/// `waitedRunText(run)`: `runText` without its leading `in `.
pub fn waited_run_text(run: &WaitedRun, zone: &dyn Zone) -> JsString {
    let text = run_text(&run.lane, Some(run.since), Some(run.files), run.ended, zone);
    if starts_with(&text, "in ") {
        text.slice(3, text.len_utf16())
    } else {
        text
    }
}

/// `keptYieldText(last)`: `; a yield at 16:15:47 cut 4 files after 1 s of their run (...)`.
pub fn kept_yield_text(last: &LastYield, zone: &dyn Zone) -> String {
    let one = last.files.len() == 1;
    let cut = if one {
        "1 file".to_owned()
    } else {
        format!("{} files", last.files.len())
    };
    let their = if one { "its" } else { "their" };
    let run = match last.run_ended_at {
        None => format!(
            "; {their} run since {} is still stopping",
            time_text(last.run_started_at, zone)
        ),
        Some(end) => format!(
            " after {} s of {their} run",
            num(js_max(0.0, js_round((end - last.run_started_at) / 1000.0)))
        ),
    };
    let bound = num(YIELD_REMAINDER_MS / 1000.0);
    let why = if last.by_remainder {
        format!(
            "estimated remainder {} s, over {bound} s",
            num(js_round(last.remainder_ms / 1000.0))
        )
    } else {
        format!("{bound} s past its estimate")
    };
    let to = match last.to {
        YieldTo::Edit => "to an edit's work",
        YieldTo::Promoted => "to a promoted file",
        YieldTo::Runner => "to the runner part",
    };
    format!(
        "; a yield at {} cut {cut}{run} ({to}; {why})",
        time_text(last.at, zone)
    )
}

/// `noKeptYieldText(since)`.
pub fn no_kept_yield_text(since: f64, zone: &dyn Zone) -> String {
    format!(
        "; no yield kept since the daemon started at {}",
        time_text(since, zone)
    )
}

/// `usualText(ms)`: `5 ms`, `0.4 s`, `12 s`, `3 min 5 s`.
fn usual_text(ms: f64) -> String {
    if ms < 100.0 {
        return format!("{} ms", num(js_max(1.0, js_round(ms))));
    }
    if ms < 10_000.0 {
        return format!("{} s", num(js_round(ms / 100.0) / 10.0));
    }
    duration_text(ms)
}

/// `n.toLocaleString("en-US")` for the values `timesText` gives: `NaN`, `∞`, `-0`, and a whole
/// number in groups of three (the shortest decimal of the double, as ICU formats it). A
/// fraction cannot reach here (`NOTES.md`); it would print up to three digits.
fn en_us(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "∞" } else { "-∞" }.into();
    }
    let sign = if n.is_sign_negative() { "-" } else { "" };
    // Rust writes a double's shortest round-trip digits without an exponent.
    let plain = if n.fract() == 0.0 {
        format!("{}", n.abs())
    } else {
        let fixed = to_fixed(n.abs(), 3);
        fixed.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    let (whole, fraction) = plain.split_once('.').unwrap_or((&plain, ""));
    let mut grouped = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    if fraction.is_empty() {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped}.{fraction}")
    }
}

/// `timesText(ratio)`: `600`, `12,000`: a ratio rounded to two significant digits.
fn times_text(ratio: f64) -> String {
    let digits = js_max(0.0, js_floor(js_max(1.0, ratio).log10()) - 1.0);
    let scale = 10f64.powf(digits);
    en_us(js_round(ratio / scale) * scale)
}

/// `overrunText(o)`: `; it has run 4 min 2 s, about 600x its usual 0.4 s, so it may be hung;
/// the lane runs its next tiers beside it, and its run's deadline is 16:30:12`.
pub fn overrun_text(o: &FileOverrun, zone: &dyn Zone) -> String {
    let ran = format!("it has run {}", duration_text_by(o.ran_ms, js_floor));
    let usual = match o.usual_ms {
        // `usualMs === null || usualMs <= 0`; `NaN` is neither, and reads as known.
        Some(u) if u > 0.0 || u.is_nan() => format!(
            "about {}x its usual {}",
            times_text(o.ran_ms / u),
            usual_text(u)
        ),
        _ => "with no usual time known".to_owned(),
    };
    let deadline = o.deadline.map_or(String::new(), |d| {
        format!(", and its run's deadline is {}", time_text(d, zone))
    });
    let lane = match o.lane_waits {
        None => "the lane runs its next tiers beside it",
        Some(LaneWaits::Either) => {
            "it runs beside another tier, so the lane's next tiers wait for one of the two to end"
        }
        Some(LaneWaits::It) => {
            "the tier it ran beside has ended and no tier starts beside it, so the lane's next tiers wait for it to end"
        }
    };
    format!("; {ran}, {usual}, so it may be hung; {lane}{deadline}")
}
