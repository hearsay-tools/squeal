//! `src/core/status/next-step.ts`: what advances a test file without a verdict, one pure
//! mapping from its `Standing` to its group's reason and next step.

use squeal_json::JsString;
use squeal_zone::iso::{InvalidTime, iso_string};

use crate::js;
use crate::js::num;
use crate::retry::load_text;
use crate::views::Moment;
use crate::work::feed_late::runners_have;
use crate::work::holds::on_hold_text;
use crate::work::next_step_tier::{kept_on_queued, queued_step, running_step, yield_text};
use crate::work::slot_holders::slot_holders_text;
use crate::work::standing::{Outage, Standing, TierYield, Verdict, WaitedRun};
use crate::work::tier_text::waited_run_text;
use crate::work::views::Hold;
use crate::zone::{Zone, time_text};

pub use crate::work::next_step_tier::{ASKS_AGAIN, batch_text, remainder_seconds};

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

pub(crate) fn command(args: impl Into<JsString>, text: &'static str) -> Step {
    Step::Command {
        args: args.into(),
        text,
        said: false,
    }
}

pub(crate) fn none(text: &'static str) -> Step {
    Step::None { text }
}

pub(crate) fn same(reason: impl Into<JsString>, step: Step) -> NextStep {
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
            queue_unknown,
        } => {
            let last = match verdict {
                None => "ran",
                Some(Verdict::Pass) => "passed",
                Some(Verdict::Fail) => "failed",
                Some(Verdict::Skip) => "skipped",
            };
            NextStep {
                reason: format!(
                    "last {last} at other inputs{}{}",
                    not_queued(*queue_unknown),
                    lookup_only_text(*lookup_only)
                )
                .into(),
                short: js!["stale", not_queued(*queue_unknown)],
                step: retry(*not_current, String::new()),
            }
        }
        Standing::NeverRun {
            lookup_only,
            not_current,
            queue_unknown,
        } => NextStep {
            reason: format!(
                "never run at {{its}} inputs{}{}",
                not_queued(*queue_unknown),
                lookup_only_text(*lookup_only)
            )
            .into(),
            short: js!["never run", not_queued(*queue_unknown)],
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
                Hold::Settings { .. } => command("setup --check", "{command} names each problem"),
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

/// What holds the queue back from a file with no phase, or that its daemon did not tell it.
fn not_queued(unknown: bool) -> &'static str {
    if unknown {
        "; a run may already be queued"
    } else {
        ", nothing queued {it}"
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
