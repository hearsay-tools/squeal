//! The pending retries of status's `Outstanding:` block (`src/core/status/outstanding-text.ts`):
//! `retryText`, `retryStateText`, and `splitByGate`, which splits a group of `load` retries the
//! closed gate holds by each file's own wait.

use std::collections::HashMap;

use squeal_json::JsString;

use crate::js;
use crate::js::{js_max, js_min};
use crate::retry::{hold_text, load_allows, load_retry_due, waits_text};
use crate::retry_views::{GateWait, HostLoad, RetryReason};
use crate::views::TestFileRef;
use crate::words::plural;
use crate::work::focused::file_id;
use crate::work::outstanding::shown_text;
use crate::work::views::{Outstanding, OutstandingGroup, RetryStanding, RetryWaits, WorkSnapshot};
use crate::zone::{Zone, time_text};

/// `retryText(standing, files, s, now, command)`: a retry asked and not ended.
pub(crate) fn retry_text(
    r: &RetryStanding,
    files: &[TestFileRef],
    s: &WorkSnapshot,
    now: f64,
    command: &JsString,
    zone: &dyn Zone,
) -> JsString {
    let asked = if r.no_result {
        "no result at its inputs"
    } else {
        r.reason.name()
    };
    js![
        plural(files.len() as f64, "test file"),
        " with a pending retry (",
        asked,
        "): ",
        shown_text(files),
        "; ",
        retry_state_text(r, files, s, now, command, zone)
    ]
}

/// `retryStateText(...)`: running, queued here or elsewhere, or not queued yet.
fn retry_state_text(
    r: &RetryStanding,
    files: &[TestFileRef],
    s: &WorkSnapshot,
    now: f64,
    command: &JsString,
    zone: &dyn Zone,
) -> JsString {
    let running_since = match &r.waits {
        Some(RetryWaits::Running { since }) => Some(*since),
        _ => r.running_since,
    };
    if let Some(since) = running_since {
        return format!("running since {}", time_text(since, zone)).into();
    }
    if r.elsewhere {
        return "queued by another worktree's daemon; whether its run started is not known here"
            .into();
    }
    if let Some(RetryWaits::Held(wait)) = &r.waits {
        return js!["queued and not started", hold_text(wait, command, zone)];
    }
    let reason = if r.no_result {
        RetryReason::Environment
    } else {
        r.reason
    };
    let gates = gate_times(s);
    let times: Vec<f64> = files
        .iter()
        .filter_map(|f| gates.get(&id(f)).copied())
        .collect();
    let gate = match times.split_first() {
        None => GateWait {
            since: None,
            latest: None,
            now,
        },
        Some((first, rest)) => GateWait {
            since: Some(rest.iter().fold(*first, |a, b| js_min(a, *b))),
            latest: Some(rest.iter().fold(*first, |a, b| js_max(a, *b))),
            now,
        },
    };
    waits_text(reason, &load_of(s), Some(&gate)).into()
}

/// `loadOf(s)`: the load the pending retries were read with.
fn load_of(s: &WorkSnapshot) -> HostLoad {
    let p = s.pending_retries.as_ref();
    HostLoad {
        one_minute: p.and_then(|p| p.load_average),
        cpus: p.map_or(1.0, |p| p.cpus),
    }
}

fn id(f: &TestFileRef) -> Vec<u16> {
    file_id(&f.project, &f.path)
}

/// `gateTimes(s)`: each pending retry's file and when a daemon first met the gate closed on it;
/// a later retry of the same file replaces an earlier one, as `Map#set` does.
fn gate_times(s: &WorkSnapshot) -> HashMap<Vec<u16>, f64> {
    let mut times = HashMap::new();
    for r in s.pending_retries.iter().flat_map(|p| &p.retries) {
        if let Some(at) = r.gate_closed_at {
            times.insert(id(&r.test_file), at);
        }
    }
    times
}

/// `splitByGate(groups, s, now)`: a group of `load` retries the closed gate holds splits by each
/// file's own wait: at the bound, still waiting, then not met yet.
pub(crate) fn split_by_gate(
    groups: Vec<OutstandingGroup>,
    s: &WorkSnapshot,
    now: f64,
) -> Vec<OutstandingGroup> {
    let load = load_of(s);
    let closed = load.one_minute.is_some() && !load_allows(&load);
    let gates = gate_times(s);
    groups
        .into_iter()
        .flat_map(|group| {
            let gated = matches!(&group.standing, Outstanding::Retry(r) if gated_by(r));
            if !closed || !gated {
                return vec![group];
            }
            let since = |f: &TestFileRef| gates.get(&id(f)).copied();
            let part = |keep: &dyn Fn(Option<f64>) -> bool| -> Vec<TestFileRef> {
                group
                    .files
                    .iter()
                    .filter(|f| keep(since(f)))
                    .cloned()
                    .collect()
            };
            let parts = [
                part(&|at| at.is_some_and(|at| load_retry_due(at, now))),
                part(&|at| at.is_some_and(|at| !load_retry_due(at, now))),
                part(&|at| at.is_none()),
            ];
            parts
                .into_iter()
                .filter(|p| !p.is_empty())
                .map(|files| OutstandingGroup {
                    standing: group.standing.clone(),
                    files,
                })
                .collect()
        })
        .collect()
}

/// `gatedBy(standing)`: a `load` retry with a result that no daemon queued yet.
fn gated_by(r: &RetryStanding) -> bool {
    let queued = r.elsewhere || r.waits.is_some();
    r.reason == RetryReason::Load && !r.no_result && r.running_since.is_none() && !queued
}
