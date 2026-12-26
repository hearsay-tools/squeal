//! `src/core/retry/text.ts`: the words status uses for a known failure's facts and a retry.
//!
//! The pure helpers it calls come along: `loadAllows` (`retry/load.ts`), `loadRetryDue` and
//! `LOAD_RETRY_WAIT_MS` (`retry/gate.ts`), and `NO_EARLIER_PASS_TEXT` (`state/flaky.ts`).

use squeal_json::JsString;

use crate::group::followed_groups_text;
use crate::js;
use crate::js::{js_floor, js_max, num, to_fixed};
use crate::retry_views::{
    GateWait, GroupLane, HoldWait, HostLoad, RecordedFacts, RetryFact, RetryOutcome, RetryReason,
};
use crate::slow::slot_wait_text;
use crate::views::{LaneWait, Moment};
use crate::words::{duration_text_by, shell_word};
use crate::zone::{Zone, time_text};

/// `LOAD_RETRY_WAIT_MS`: the most a `load` retry waits for the load gate.
pub const LOAD_RETRY_WAIT_MS: f64 = 600_000.0;

/// `NO_EARLIER_PASS_TEXT` (`state/flaky.ts`).
pub const NO_EARLIER_PASS_TEXT: &str = "no pass at these inputs is on record before";

/// `RECORDED_UNKNOWN_TEXT`: a known failure whose producing result no stored row is.
pub const RECORDED_UNKNOWN_TEXT: &str = "recorded at an unknown time and load: the result that produced it is no longer identifiable in the store";

/// A known failure of a file that keeps no result (032-875).
pub fn unsaved_text(revision: f64) -> String {
    let at = num(revision);
    format!("seen by a run at revision {at}, not a saved result")
}

/// `loadAllows(load)`: no load average, or one below the CPU count.
pub fn load_allows(load: &HostLoad) -> bool {
    load.one_minute.is_none_or(|one| one < load.cpus)
}

/// `loadRetryDue(since, now)`: the gate has been closed `LOAD_RETRY_WAIT_MS`.
pub fn load_retry_due(since: f64, now: f64) -> bool {
    now - since >= LOAD_RETRY_WAIT_MS
}

/// `loadText(load)`: `load average 12.40 on 8 CPUs`, or that it is not known.
pub fn load_text(load: &HostLoad) -> String {
    let unit = if load.cpus == 1.0 { "CPU" } else { "CPUs" };
    let cpus = format!("{} {unit}", num(load.cpus));
    match load.one_minute {
        None => format!("load average not known on {cpus}"),
        Some(one) => format!("load average {} on {cpus}", to_fixed(one, 2)),
    }
}

/// `waitedText(ms)`: rounded down, so it does not read `10 min` before its bound.
fn waited_text(ms: f64) -> String {
    duration_text_by(ms, js_floor)
}

/// `waitsText(reason, load, gate)`: what a pending request no daemon has queued yet waits for.
pub fn waits_text(reason: RetryReason, load: &HostLoad, gate: Option<&GateWait>) -> String {
    let next = "the daemon queues its run at its next look";
    if reason == RetryReason::Environment {
        return next.to_owned();
    }
    let now = load_text(load);
    if load.one_minute.is_none() {
        return format!("{next} ({now})");
    }
    if load_allows(load) {
        return format!("{next}: the one-minute load average is below the CPU count ({now} now)");
    }
    let waits = "waits for the one-minute load average to fall below the CPU count";
    let Some((gate, since)) = gate.and_then(|g| g.since.map(|s| (g, s))) else {
        return format!("{waits} ({now} now)");
    };
    let bound = waited_text(LOAD_RETRY_WAIT_MS);
    let oldest = waited_text(gate.now - since);
    if load_retry_due(since, gate.now) {
        return format!(
            "{next}: the one-minute load average stayed at or above the CPU count for {bound}, the most a load retry waits ({now} now)"
        );
    }
    let newest = waited_text(gate.now - gate.latest.unwrap_or(since));
    if newest != oldest {
        return format!(
            "{waits}: at or above it for {newest} to {oldest}, by file, of at most {bound}, then each runs once anyway ({now} now)"
        );
    }
    format!(
        "{waits}: at or above it for {oldest} of at most {bound}, then runs once anyway ({now} now)"
    )
}

/// `holdText(wait, command)`: what holds a queued run that has not started, after "it has not
/// started": `: fast work goes first (a run open since 12:00:03)`, or `; what holds it is not
/// known`.
pub fn hold_text(wait: &HoldWait, command: &JsString, zone: &dyn Zone) -> JsString {
    let at = |since: f64| time_text(since, zone);
    match wait {
        HoldWait::Group { .. } => group_hold_text(wait, command, zone),
        HoldWait::Tier { since } => {
            format!(": the tier of its lane runs first, since {}", at(*since)).into()
        }
        HoldWait::Fast { since: None } => ": fast work goes first".into(),
        HoldWait::Fast { since: Some(since) } => {
            format!(": fast work goes first (a run open since {})", at(*since)).into()
        }
        HoldWait::Slow { since } => {
            format!(": the slow tier runs other files, since {}", at(*since)).into()
        }
        HoldWait::Slot { slot: Some(slot) } => js![
            ": the slow tier waits for ",
            slot_wait_text(&"the slow slot".into(), *slot)
        ],
        HoldWait::Slot { slot: None } => ": the slow tier waits for capacity; whether the slow slot or the shared worker pool holds it is not known".into(),
        HoldWait::Pool => ": the slow tier waits for the shared worker pool".into(),
        HoldWait::Load => ": the slow tier waits for the host load to drop".into(),
        HoldWait::Idle => ": the slow tier waits for the agent to pause".into(),
        HoldWait::Unknown => "; what holds it is not known".into(),
    }
}

/// `groupHoldText(wait, command)`: a configured group's queued file, by its group.
fn group_hold_text(wait: &HoldWait, command: &JsString, zone: &dyn Zone) -> JsString {
    let HoldWait::Group {
        group: name,
        at,
        after,
        lane,
    } = wait
    else {
        return JsString::new();
    };
    let group = js!["the ", name, " group"];
    let run = js!["; `", command, " run ", name, "` runs it now"];
    let Some(lane) = lane else {
        return match at {
            Moment::Commit => js![
                ": ",
                group,
                " runs at a commit only the files that commit changes",
                run
            ],
            Moment::Manual => js![": ", group, " waits for `", command, " run ", name, "`"],
            _ => js!["; what holds it in ", group, " is not known"],
        };
    };
    let (wait, slot) = match lane {
        GroupLane::Running { since } => {
            return js![
                ": ",
                group,
                " runs other files, since ",
                time_text(*since, zone)
            ];
        }
        GroupLane::Waiting { wait, slot } => (*wait, *slot),
    };
    match (wait, slot) {
        (LaneWait::Fast, _) => js![": ", group, " waits for ", followed_groups_text(after)],
        (LaneWait::Slot, Some(slot)) => {
            let text = slot_wait_text(&js!["the ", name, " group's slot"], slot);
            js![": ", group, " waits for ", text]
        }
        (LaneWait::Slot, None) => js![
            ": ",
            group,
            " waits for capacity; whether the ",
            name,
            " group's slot or the shared worker pool holds it is not known"
        ],
        (LaneWait::Pool, _) => js![": ", group, " waits for the shared worker pool"],
        (LaneWait::Load, _) => js![": ", group, " waits for the host load to drop", run],
        (LaneWait::Idle, _) => js![": ", group, " waits for the agent to pause", run],
    }
}

/// `outcomeText(outcome)`: how an ended request ended.
fn outcome_text(outcome: RetryOutcome) -> &'static str {
    match outcome {
        RetryOutcome::Passed => "it passed",
        RetryOutcome::Failed => "it failed again",
        RetryOutcome::Unknown => "its run gave no result",
        RetryOutcome::Cancelled => "it was withdrawn",
        // `RetryOutcome` has no `pending`; `retryText` never asks for it.
        RetryOutcome::Pending => "undefined",
    }
}

/// `retryText(fact)`: `retry asked (load) at these inputs: it passed`, or `..., pending`.
pub fn retry_text(fact: &RetryFact) -> String {
    let asked = format!("retry asked ({}) at these inputs", fact.reason.name());
    match fact.outcome {
        RetryOutcome::Pending => format!("{asked}, pending"),
        outcome => format!("{asked}: {}", outcome_text(outcome)),
    }
}

/// `agoText(ms)`: `just now` under a minute, then minutes, hours and days.
pub fn ago_text(ms: f64) -> String {
    let minutes = js_floor(js_max(0.0, ms) / 60_000.0);
    if minutes < 1.0 {
        return "just now".to_owned();
    }
    if minutes < 120.0 {
        return format!("{} min ago", num(minutes));
    }
    let hours = js_floor(minutes / 60.0);
    if hours < 48.0 {
        return format!("{} h ago", num(hours));
    }
    format!("{} d ago", num(js_floor(hours / 24.0)))
}

/// `RetryCommandWords`: how a printed command names the CLI and a failure's test file.
#[derive(Debug, Clone, PartialEq)]
pub struct RetryCommandWords {
    pub command: JsString,
    /// The test file from the reader's directory, unquoted.
    pub path: JsString,
}

/// `loadPerCpuText(loadPerCpu)`: the load per CPU a failure's run had.
pub fn load_per_cpu_text(load_per_cpu: Option<f64>) -> String {
    match load_per_cpu {
        None => "load per CPU then not recorded".to_owned(),
        Some(load) => format!("load {} per CPU when it ran", to_fixed(load, 2)),
    }
}

/// `recordedText(facts, here, now, words)`: a known failure's facts at registration.
pub fn recorded_text(
    facts: &RecordedFacts,
    here: &JsString,
    now: f64,
    words: &RetryCommandWords,
) -> JsString {
    let fresh = facts.no_earlier_pass == Some(true);
    let retry = match facts.retry {
        None => js![
            retry_state_text(facts),
            load_retry_text(facts.load_per_cpu, words, fresh)
        ],
        Some(_) => retry_state_text(facts).into(),
    };
    let lead = if fresh {
        format!("{NO_EARLIER_PASS_TEXT} this failure: look first at the changed files it reads; ")
    } else {
        String::new()
    };
    js![lead, recorded_where_text(facts, here, now), "; ", retry]
}

/// `ranWhereText(remote, label)`: `in container <target>`, or `<label> <remote>`.
pub fn ran_where_text(remote: &JsString, label: &str) -> JsString {
    let container: Vec<u16> = "container ".encode_utf16().collect();
    let units: Vec<u16> = remote.units().collect();
    if units.starts_with(&container) {
        js!["in ", remote]
    } else {
        js![label, " ", remote]
    }
}

/// `recordedWhereText(facts, here, now)`: `recorded 3 min ago in this worktree at revision 4,
/// load 2.00 per CPU when it ran`.
pub fn recorded_where_text(facts: &RecordedFacts, here: &JsString, now: f64) -> JsString {
    let place = if facts.worktree_id == *here {
        "this worktree".into()
    } else {
        match &facts.worktree_root {
            Some(root) => root.clone(),
            None => js!["worktree ", facts.worktree_id],
        }
    };
    let ago = facts
        .recorded_at
        .map_or(String::new(), |at| format!(" {}", ago_text(now - at)));
    let remote = match &facts.remote {
        None => JsString::new(),
        Some(remote) => js![" ", ran_where_text(remote, "on remote")],
    };
    let revision = num(facts.revision);
    let load = load_per_cpu_text(facts.load_per_cpu);
    js![
        "recorded",
        ago,
        remote,
        " in ",
        place,
        " at revision ",
        revision,
        ", ",
        load
    ]
}

/// `retryStateText(facts)`: the retry asked at a failure's inputs, or that none was.
pub fn retry_state_text(facts: &RecordedFacts) -> String {
    match &facts.retry {
        None => "no retry asked at these inputs".to_owned(),
        Some(fact) => retry_text(fact),
    }
}

/// `busyLoad(loadPerCpu)`: a load a `load` retry would wait out, one CPU's share or more.
pub fn busy_load(load_per_cpu: Option<f64>) -> bool {
    load_per_cpu.is_some_and(|load| {
        !load_allows(&HostLoad {
            one_minute: Some(load),
            cpus: 1.0,
        })
    })
}

/// `loadRetryText`: the `squeal retry <file> --reason load` a busy run's failure names.
fn load_retry_text(load_per_cpu: Option<f64>, words: &RetryCommandWords, fresh: bool) -> JsString {
    if !busy_load(load_per_cpu) {
        return JsString::new();
    }
    let when = if fresh {
        "if the changed files are not the cause, "
    } else {
        ""
    };
    js![
        "; ",
        when,
        "`",
        words.command,
        " retry ",
        shell_word(&words.path),
        " --reason load` runs it once more when the one-minute load average is below the CPU count"
    ]
}
