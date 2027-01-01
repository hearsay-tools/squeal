//! The running and queued rows of `nextStep`'s table (`src/core/status/next-step.ts`):
//! `runningStep`, `queuedStep`, `keptOnQueued`, the yield and pool-wait words and `batchText`.

use squeal_json::JsString;

use crate::js;
use crate::js::{js_max, js_min, js_round, num};
use crate::words::shell_word;
use crate::work::next_step::{NextStep, Step, command, none, same};
use crate::work::next_step_text::literal;
use crate::work::standing::{BatchPlace, PoolWait, Queued, Running, TierYield};
use crate::work::tier_text::{
    YIELD_REMAINDER_MS, is_group_lane, is_slow_lane, kept_yield_text, lane_group, lane_text,
    no_kept_yield_text, overrun_text, run_text,
};
use crate::zone::{Zone, time_text};

pub(crate) const NOT_INTERRUPTED: &str =
    "no command runs {it} sooner (a running tier is not interrupted)";
const SHOWS_RUN: &str = "{command} shows its run and the run log";
const NOT_YIELDING: &str =
    "no command runs {it} sooner (a running tier that does not yield is waited for)";
/// `ASKS_AGAIN` (`src/core/scheduler/pool-wait.ts`), `CAPACITY_RECHECK_MS` 2 s.
pub const ASKS_AGAIN: &str = "the daemon asks again every 2 s";

/// `remainderSeconds(ms)`: whole seconds, never below 0.
pub fn remainder_seconds(remainder_ms: f64) -> f64 {
    js_max(0.0, js_round(remainder_ms / 1000.0))
}

fn bound_s() -> String {
    num(YIELD_REMAINDER_MS / 1000.0)
}

/// `yieldText(tier, what)`: `; the tier yields`, or why it does not.
pub(crate) fn yield_text(tier: &TierYield, what: &str, zone: &dyn Zone) -> String {
    let no = |why: &str| format!("; the {what} does not yield: {why}");
    match tier {
        TierYield::Yields => format!("; the {what} yields"),
        TierYield::Remainder { remainder_ms } => no(&format!(
            "its estimated remainder was {} s, not over {} s",
            num(remainder_seconds(*remainder_ms)),
            bound_s()
        )),
        TierYield::Overrun { yields_at } => format!(
            "; the {what} has run past its estimate and yields at {}, {} s past it",
            time_text(*yields_at, zone),
            bound_s()
        ),
        TierYield::Cut => no("it holds a file a yield already cut at its key"),
        TierYield::Turn => no("it is the backlog's turn"),
        TierYield::Runner => no("its runner runs each tier to its end"),
        TierYield::Named => no("it runs a file this wait or an earlier one selected"),
    }
}

/// `yieldStep(tier)`: nothing while it yields or names its bound, else that it is waited for.
fn yield_step(tier: &TierYield) -> Step {
    let bounded = matches!(tier, TierYield::Yields | TierYield::Overrun { .. });
    none(if bounded { "" } else { NOT_YIELDING })
}

/// `keptOnQueued(s, step)`: a queued line names the last yield in its lane.
pub(crate) fn kept_on_queued(q: &Queued, step: NextStep, zone: &dyn Zone) -> NextStep {
    match &q.last_yield {
        None => step,
        Some(last) => NextStep {
            reason: js![step.reason, kept_yield_text(last, zone)],
            ..step
        },
    }
}

/// `gateText(gate)` (`src/core/scheduler/pool-wait.ts`).
fn gate_text(pool: &PoolWait) -> String {
    let cores = pool.busy_cores.map_or(String::new(), |busy| {
        format!(
            "{} of {} cores in use; ",
            num(js_min(pool.cpus, js_round(busy))),
            num(pool.cpus)
        )
    });
    format!(
        "{cores}Squeal's daemons hold {} of {} test slots",
        num(pool.grants),
        num(pool.host_slots)
    )
}

/// `poolWaitText(pool)`.
fn pool_wait_text(pool: &PoolWait, zone: &dyn Zone) -> String {
    format!(
        "waiting for CPU since {}: the host is busy ({}); {ASKS_AGAIN}",
        time_text(pool.since, zone),
        gate_text(pool)
    )
}

pub(crate) fn running_step(r: &Running, named: bool, zone: &dyn Zone) -> NextStep {
    let several = r.files.is_some_and(|n| n > 1.0);
    let pool = r.pool.as_ref().map_or(String::new(), |p| {
        format!("; back from the remote, {}", pool_wait_text(p, zone))
    });
    let place = js![
        run_text(&r.lane, r.since, r.files, r.ended, zone),
        batch_text(r.batch.as_ref(), zone),
        pool
    ];
    let kept = match (&r.last_yield, r.yields_since) {
        (Some(last), _) => kept_yield_text(last, zone),
        (None, Some(since)) if named => no_kept_yield_text(since, zone),
        _ => String::new(),
    };
    if let Some(o) = &r.overrun {
        let over = js![place, overrun_text(o, zone)];
        return NextStep {
            reason: js![over, kept],
            short: over,
            step: command(js!["why ", shell_word(&o.path)], SHOWS_RUN),
        };
    }
    let slow = is_slow_lane(&r.lane);
    if slow || (is_group_lane(&r.lane) && r.yields.is_none()) {
        let pass = if slow {
            "slow".into()
        } else {
            lane_group(&r.lane)
        };
        let setup = r.setup.as_ref().map_or(JsString::new(), |file| {
            let named_file = if file.is_empty() {
                JsString::new()
            } else {
                js![" (", file, ")"]
            };
            js![
                "; its project's global setup",
                named_file,
                " ran once when this ",
                pass,
                " pass started, and Squeal does not hold what it started, so another run of that project meanwhile may replace it"
            ]
        });
        return NextStep {
            reason: js![place, setup, kept],
            short: place,
            step: Step::Retry {
                again: true,
                note: String::new(),
                all: None,
            },
        };
    }
    if let Some(y) = &r.yields {
        let yielded = js![
            place,
            yield_text(y, if several { "tier" } else { "run" }, zone)
        ];
        return NextStep {
            reason: js![yielded, kept],
            short: yielded,
            step: yield_step(y),
        };
    }
    NextStep {
        reason: js![place, kept],
        short: place,
        step: none(if several { NOT_INTERRUPTED } else { "" }),
    }
}

pub(crate) fn queued_step(q: &Queued, named: bool, zone: &dyn Zone) -> NextStep {
    let promoted = q.promoted == Some(true);
    let batch = batch_text(q.batch.as_ref(), zone);
    let Some(behind) = q.behind else {
        if let Some(now) = &q.running_now {
            let path = literal(&now.path);
            let runs = match now.others {
                0.0 => js![path, ", which runs"],
                1.0 => js![path, " and 1 other test file, which run"],
                n => js![path, " and ", num(n), " other test files, which run"],
            };
            let place = if promoted {
                js!["queued, promoted", batch, ", "]
            } else {
                "queued ".into()
            };
            return same(
                js![
                    place,
                    "behind ",
                    runs,
                    " now in the ",
                    lane_text(&q.lane),
                    " lane"
                ],
                if named { none("") } else { retry_later() },
            );
        }
        if promoted {
            return same(js!["queued, promoted", batch], none(""));
        }
        if let Some(until) = q.quiet_until {
            let why = if q.quiet_catch_up {
                "120 s after the last edit that queued catch-up of it"
            } else {
                "20 s after the last edit that queued a file of it, since an edit cancelled its backlog tier"
            };
            return same(
                js![
                    "queued: the ",
                    lane_text(&q.lane),
                    " lane waits for quiet until ",
                    time_text(until, zone),
                    ", ",
                    why
                ],
                command("run --all", "{command} ends the wait"),
            );
        }
        if let Some(pool) = &q.pool {
            return same(format!("queued, {}", pool_wait_text(pool, zone)), none(""));
        }
        return NextStep {
            reason: "queued; no run is open and nothing recorded holds {it}".into(),
            short: "queued, nothing recorded holds {it}".into(),
            step: none(
                "the store records no reason the daemon has not taken {it} (`{squeal} status --json` lists each file's state)",
            ),
        };
    };
    let of = match q.files {
        None => String::new(),
        Some(1.0) => " of 1 test file".into(),
        Some(n) => format!(" of {} test files", num(n)),
    };
    let tier = js![
        "behind the ",
        lane_text(&q.lane),
        " tier",
        of,
        " running since ",
        time_text(behind, zone)
    ];
    let reason = if promoted {
        js!["queued, promoted", batch, ", ", tier]
    } else {
        js!["queued ", tier]
    };
    match &q.yields {
        Some(y) => same(
            js![reason, yield_text(y, "tier", zone)],
            if named { yield_step(y) } else { retry_later() },
        ),
        None => same(
            reason,
            if named {
                none(NOT_INTERRUPTED)
            } else {
                retry_later()
            },
        ),
    }
}

/// `batchText(batch)`: `, in batch 2 of 3 (4 files), after batch 1`; empty outside a batch and
/// for the only batch before its tier starts.
pub fn batch_text(batch: Option<&BatchPlace>, zone: &dyn Zone) -> String {
    let Some(b) = batch else {
        return String::new();
    };
    if b.of == 1.0 && b.estimated_end.is_none() {
        return String::new();
    }
    let files = if b.files == 1.0 {
        "1 file".to_owned()
    } else {
        format!("{} files", num(b.files))
    };
    let end = match b.estimated_end {
        Some(t) => format!(", its tier estimated to end at {}", time_text(t, zone)),
        None if b.position > 1.0 => format!(", after batch {}", num(b.position - 1.0)),
        None => ", its tier not started yet".to_owned(),
    };
    format!(
        ", in batch {} of {} ({files}){end}",
        num(b.position),
        num(b.of)
    )
}

/// `retryLater()`: outside a named wait, `status --wait` names a file to move it ahead.
fn retry_later() -> Step {
    command(
        "status --wait 60000 <test file>",
        "{command} moves a named one ahead when that tier ends",
    )
}
