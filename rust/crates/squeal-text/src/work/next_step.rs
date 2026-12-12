//! `src/core/status/next-step.ts`: what advances a test file without a verdict, one pure
//! mapping from its `Standing` to its group's reason and next step.

use squeal_json::JsString;
use squeal_zone::iso::{InvalidTime, iso_string};

use crate::js;
use crate::js::{js_max, js_min, js_round, num};
use crate::retry::load_text;
use crate::views::Moment;
use crate::words::shell_word;
use crate::work::feed_late::runners_have;
use crate::work::holds::on_hold_text;
use crate::work::slot_holders::slot_holders_text;
use crate::work::standing::{
    BatchPlace, Outage, PoolWait, Queued, Running, Standing, TierYield, Verdict, WaitedRun,
};
use crate::work::tier_text::{
    YIELD_REMAINDER_MS, is_group_lane, is_slow_lane, kept_yield_text, lane_group, lane_text,
    no_kept_yield_text, overrun_text, run_text, waited_run_text,
};
use crate::work::views::Hold;
use crate::zone::{Zone, time_text};

/// `Step`: what advances a group. In `text`, `{command}` stands for the command in backticks,
/// `{squeal}` for the CLI, `{it}` for "it" or "them" and `{its}` for "its" or "their".
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// `retry` runs them once; `again`, a one-file rerun after an environment failure; `all`,
    /// the worktree's test files not current.
    Retry {
        again: bool,
        note: String,
        all: Option<f64>,
    },
    /// Squeal's own command; `said`, the reason already names it.
    Command {
        args: JsString,
        text: &'static str,
        said: bool,
    },
    /// Another tool's command.
    Shell {
        command: JsString,
        text: &'static str,
    },
    /// Nothing runs them sooner, and why; empty when nothing is needed.
    None { text: &'static str },
}

/// `NextStep`.
#[derive(Debug, Clone, PartialEq)]
pub struct NextStep {
    pub reason: JsString,
    pub short: JsString,
    pub step: Step,
}

const NOT_INTERRUPTED: &str = "no command runs {it} sooner (a running tier is not interrupted)";
const SHOWS_RUN: &str = "{command} shows its run and the run log";
const NOT_YIELDING: &str =
    "no command runs {it} sooner (a running tier that does not yield is waited for)";
/// `ASKS_AGAIN` (`src/core/scheduler/pool-wait.ts`), `CAPACITY_RECHECK_MS` 2 s.
pub const ASKS_AGAIN: &str = "the daemon asks again every 2 s";

fn command(args: impl Into<JsString>, text: &'static str) -> Step {
    Step::Command {
        args: args.into(),
        text,
        said: false,
    }
}

fn none(text: &'static str) -> Step {
    Step::None { text }
}

fn same(reason: impl Into<JsString>, step: Step) -> NextStep {
    let reason = reason.into();
    NextStep {
        short: reason.clone(),
        reason,
        step,
    }
}

fn retry(not_current: Option<f64>, note: String) -> Step {
    Step::Retry {
        again: false,
        note,
        all: not_current,
    }
}

/// `remainderSeconds(ms)`: whole seconds, never below 0.
pub fn remainder_seconds(remainder_ms: f64) -> f64 {
    js_max(0.0, js_round(remainder_ms / 1000.0))
}

fn bound_s() -> String {
    num(YIELD_REMAINDER_MS / 1000.0)
}

/// `yieldText(tier, what)`: `; the tier yields`, or why it does not.
fn yield_text(tier: &TierYield, what: &str, zone: &dyn Zone) -> String {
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

/// `nextStep(s, { named })`. `Err` where TypeScript's `toISOString` throws.
pub fn next_step(s: &Standing, named: bool, zone: &dyn Zone) -> Result<NextStep, InvalidTime> {
    Ok(match s {
        Standing::NoDaemon { since, revision } => {
            let since = match since {
                None => String::new(),
                Some(t) => format!(" since {}", iso_string(*t)?),
            };
            same(
                format!(
                    "no daemon has validated{since}; results are as of revision {}",
                    num(*revision)
                ),
                command("start", "{command} starts one"),
            )
        }
        Standing::Unlisted {
            revision,
            call_bound_ms,
            yields,
            run,
            runners,
        } => same(
            unlisted_text(
                *revision,
                *call_bound_ms,
                yields.as_ref(),
                run.as_ref(),
                runners.as_deref(),
                zone,
            ),
            if named {
                none("")
            } else {
                command("status --wait 60000", "{command} waits for it")
            },
        ),
        Standing::Stale {
            verdict,
            lookup_only,
            not_current,
        } => {
            let last = match verdict {
                None => "ran",
                Some(Verdict::Pass) => "passed",
                Some(Verdict::Fail) => "failed",
                Some(Verdict::Skip) => "skipped",
            };
            NextStep {
                reason: format!(
                    "last {last} at other inputs, nothing queued {{it}}{}",
                    lookup_only_text(*lookup_only)
                )
                .into(),
                short: "stale, nothing queued {it}".into(),
                step: retry(*not_current, String::new()),
            }
        }
        Standing::NeverRun {
            lookup_only,
            not_current,
        } => NextStep {
            reason: format!(
                "never run at {{its}} inputs, nothing queued {{it}}{}",
                lookup_only_text(*lookup_only)
            )
            .into(),
            short: "never run, nothing queued {it}".into(),
            step: retry(*not_current, String::new()),
        },
        Standing::TimedOut {
            reason,
            load,
            not_current,
        } => {
            let note = match load {
                Some(l) if l.one_minute.is_some_and(|m| m >= l.cpus) => format!(
                    " ({} now: under that load {{it}} may time out again)",
                    load_text(l)
                ),
                _ => String::new(),
            };
            NextStep {
                reason: js![
                    reason,
                    "; Squeal does not run {it} again at these inputs by itself"
                ],
                short: reason.clone(),
                step: retry(*not_current, note),
            }
        }
        Standing::NoResult {
            reason,
            not_current,
        } => NextStep {
            reason: reason.clone(),
            short: "no result at its inputs".into(),
            step: retry(*not_current, String::new()),
        },
        Standing::SetupFailed => same(
            "its project's global setup failed",
            command(
                "run --all --wait",
                "the next edit or {command} starts the runner again",
            ),
        ),
        Standing::Runner { reason, outage } => runner_step(reason, *outage),
        Standing::NoInstall { command: install } => same(
            "no dependencies are installed in this worktree",
            match install {
                None => none("a daemon runs {it} once the dependencies are installed"),
                Some(c) => Step::Shell {
                    command: c.clone(),
                    text: "{command} installs them",
                },
            },
        ),
        Standing::Running(r) => running_step(r, named, zone),
        Standing::Queued(q) => kept_on_queued(q, queued_step(q, named, zone), zone),
        Standing::Asked => same(
            "run asked by this wait; the daemon has not queued {it} yet",
            none(""),
        ),
        Standing::Claim { worktree, until } => {
            let until = until.map_or(String::new(), |t| {
                format!(", at most until {}", time_text(t, zone))
            });
            same(
                js!["waiting for ", worktree, "'s run of its key", until],
                none("its result is shared here when that run stores it"),
            )
        }
        Standing::Slow {
            pauses_only,
            slot,
            group,
        } => match group {
            None => {
                let when = if *pauses_only {
                    "when the agent pauses"
                } else {
                    "after the fast tests"
                };
                let slot = slot.as_ref().map_or(JsString::new(), |slot| {
                    js!["; slow slot: ", slot_holders_text(slot)]
                });
                let reason = js!["slow, run ", when, " or on {command}", slot];
                NextStep {
                    short: if *pauses_only {
                        reason.clone()
                    } else {
                        "slow".into()
                    },
                    reason,
                    step: Step::Command {
                        args: "run --slow".into(),
                        text: "",
                        said: true,
                    },
                }
            }
            Some((name, at)) => group_step(name, *at),
        },
        Standing::OnHold { hold } => same(
            js!["queued, ", on_hold_text(hold)],
            match hold {
                Hold::Merge { .. } => none("none of Squeal's commands advances {it}"),
                Hold::Command(_) => command("start", "{command} ends the hold"),
            },
        ),
        Standing::RemoteUnbound { reason } => same(js!["queued, not started: ", reason], none("")),
        Standing::Checkpoint => same(
            "a checkpoint in progress",
            command("run --all --wait", "{command} waits for it"),
        ),
    })
}

/// `runnerStep(reason, notRun)`: a lost remote's `retry`, else the runner called again.
fn runner_step(reason: &JsString, outage: Option<Outage>) -> NextStep {
    // `not connected` stays out of `retry` (row 026-74).
    let lost = matches!(outage, Some(Outage::Unreachable | Outage::Refused));
    if lost {
        return NextStep {
            reason: reason.clone(),
            short: "left unknown by a lost remote (whenLost \"not-run\")".into(),
            step: Step::Retry {
                again: false,
                note: ", asking the remote again: while it is lost nothing runs".into(),
                all: None,
            },
        };
    }
    NextStep {
        reason: reason.clone(),
        short: "no key, a runner call failed".into(),
        step: command(
            "run --all --wait",
            "the next edit or {command} calls the runner again",
        ),
    }
}

/// `groupStep(group)`: a configured group's queued file, by its moment.
fn group_step(name: &JsString, at: Moment) -> NextStep {
    let runs = match at {
        Moment::Edit => "run after each edit or on {command}",
        Moment::Pause | Moment::Stop => "run when the agent pauses or on {command}",
        Moment::Commit => "run at each commit or on {command}",
        Moment::Manual => "waits for {command}",
    };
    let reason = js!["in the ", name, " group, ", runs];
    NextStep {
        short: if at == Moment::Edit {
            js!["in the ", name, " group"]
        } else {
            reason.clone()
        },
        reason,
        step: Step::Command {
            args: js!["run ", name],
            text: "",
            said: true,
        },
    }
}

fn lookup_only_text(on: bool) -> &'static str {
    if on {
        " (the baseline is lookup-only)"
    } else {
        ""
    }
}

/// `unlistedText(s)`: the runners have not listed the revision's files, and what they wait for.
fn unlisted_text(
    revision: f64,
    call_bound_ms: f64,
    yields: Option<&TierYield>,
    run: Option<&WaitedRun>,
    runners: Option<&[JsString]>,
    zone: &dyn Zone,
) -> JsString {
    let listed = js![
        runners_have(runners, false),
        " not listed revision ",
        num(revision),
        "'s test files yet"
    ];
    if run.is_none() && yields.is_none() {
        return js![listed, "; no tier starts until the listing ends"];
    }
    let run = run.map_or(JsString::new(), |r| {
        js![" (", waited_run_text(r, zone), ")"]
    });
    let bound = format!(
        "each of its calls bounded at {} s",
        num((call_bound_ms / 1000.0).ceil())
    );
    let yielded = yields.map_or(String::new(), |y| yield_text(y, "run", zone));
    js![
        listed,
        "; it waits for the run in flight",
        run,
        ", ",
        bound,
        yielded
    ]
}

/// `keptOnQueued(s, step)`: a queued line names the last yield in its lane.
fn kept_on_queued(q: &Queued, step: NextStep, zone: &dyn Zone) -> NextStep {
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

fn running_step(r: &Running, named: bool, zone: &dyn Zone) -> NextStep {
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

fn queued_step(q: &Queued, named: bool, zone: &dyn Zone) -> NextStep {
    let promoted = q.promoted == Some(true);
    let batch = batch_text(q.batch.as_ref(), zone);
    let Some(behind) = q.behind else {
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
