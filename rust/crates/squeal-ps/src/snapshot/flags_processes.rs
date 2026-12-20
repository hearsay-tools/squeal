//! `flags-processes.ts` (spec 014 D7, the processes): a test process past its runner's bound, a
//! mark no live daemon owns, a waiter whose session is gone and a permit holder that is no
//! daemon. Without marks (D10) the first two are not evaluated; `flag` names them.

use std::cmp::Ordering::{Equal, Less};

use crate::js::math_round;
use crate::model::checkouts::PsFlag;
use crate::model::held_commands::held_pids;
use crate::model::pids::PidMap;
use crate::model::reads::NODE_COMMS;

use super::flags::{FlagContext, pid_text};
use super::model::{PsOrphan, flag_of};
use super::units::{NO_BOOT, sentence_duration};

/// One false orphan showed on a single sample.
const ORPHAN_WINDOW_MS: f64 = 1_000.0;
/// A test's own marked child lives for its test, seconds; a daemon's orphan lives on.
const ORPHAN_AGE_MS: f64 = 60_000.0;
/// C13: the reaper's grace and rounds come well within it.
const OVERDUE_MS: f64 = 60_000.0;

/// D7 `overdue-test-process`.
pub(super) fn overdue(c: &FlagContext<'_, '_>) -> PidMap<Vec<PsFlag>> {
    let model = c.model;
    let mut out: PidMap<Vec<PsFlag>> = PidMap::new();
    if !model.source.reads_marks() {
        return out;
    }
    let table = &model.second.sample.table;
    for p in &model.second.attribution.processes {
        let work = model
            .second
            .work
            .get(p.daemon_pid)
            .or_else(|| model.first.work.get(p.daemon_pid));
        let Some(work) = work.filter(|w| w.settings.timeout_ms.is_finite()) else {
            continue;
        };
        let bound = work.settings.timeout_ms + OVERDUE_MS;
        for pid in std::iter::once(p.pid).chain(p.descendants.iter().copied()) {
            let Some(row) = table.get(pid).filter(|r| r.ppid != p.daemon_pid) else {
                continue;
            };
            let age = c.age_of(row);
            if age.is_none() {
                c.name("flag overdue-test-process", NO_BOOT);
            }
            // `age <= bound` is false for `NaN`, which is flagged.
            let Some(age) = age.filter(|a| !matches!(a.partial_cmp(&bound), Some(Less | Equal)))
            else {
                continue;
            };
            if pid != p.pid && model.source.mark_of(pid).is_none() {
                continue;
            }
            let who = if pid == p.pid {
                "it is".to_owned()
            } else {
                format!(
                    "its descendant {} ({}) carries its mark, is not its daemon's child, and is",
                    pid_text(pid),
                    row.comm.to_string_lossy()
                )
            };
            let reason = format!(
                "{who} {} old, past runner.timeoutMs plus {} s",
                sentence_duration(age),
                pid_text(OVERDUE_MS / 1000.0)
            );
            let mut all = out.get(p.pid).cloned().unwrap_or_default();
            all.push(flag_of(
                "overdue-test-process",
                reason,
                Some(format!("kill {}", pid_text(pid))),
            ));
            out.insert(p.pid, all);
        }
    }
    out
}

/// D7's flagged processes no live daemon owns: `orphan-test-process`, `orphan-waiter`,
/// `foreign-permit`. A held command's processes are never one (spec 030 D6.1).
pub(super) fn orphans(c: &FlagContext<'_, '_>) -> Vec<PsOrphan> {
    let model = c.model;
    let table = &model.second.sample.table;
    let held = held_pids(&model.held_commands);
    let mut by_pid: PidMap<Vec<PsFlag>> = PidMap::new();
    let mut add = |pid: f64, flag: &'static str, reason: String| {
        if held.contains(pid) {
            return;
        }
        let mut all = by_pid.get(pid).cloned().unwrap_or_default();
        all.push(flag_of(
            flag,
            reason,
            Some(format!("kill {}", pid_text(pid))),
        ));
        by_pid.insert(pid, all);
    };
    for (pid, reason) in orphan_test_processes(c) {
        add(pid, "orphan-test-process", reason);
    }
    // The host's table: the second reads only the processes the window measures.
    let host = &model.first.sample.table;
    for row in host.iter() {
        if !NODE_COMMS.iter().any(|n| row.comm == *n)
            || row.uid.is_some_and(|uid| uid != model.places.uid)
        {
            continue;
        }
        let args = model.source.cmdline(row.pid).unwrap_or_default();
        if !args.iter().any(|a| a.ends_with("/dist/waiter.mjs")) {
            continue;
        }
        match host.get(row.ppid) {
            None => add(
                row.pid,
                "orphan-waiter",
                format!("its parent {} is gone", pid_text(row.ppid)),
            ),
            Some(parent) if row.ppid == 1.0 || parent.comm == "systemd" => add(
                row.pid,
                "orphan-waiter",
                format!(
                    "its parent is {} {}: its session is gone",
                    parent.comm.to_string_lossy(),
                    pid_text(row.ppid)
                ),
            ),
            Some(_) => {}
        }
    }
    for foreign in &model.pool.foreign {
        if table.contains(foreign.pid) || host.contains(foreign.pid) {
            add(
                foreign.pid,
                "foreign-permit",
                format!("it holds the pool permit {} and is no daemon", foreign.path),
            );
        }
    }
    // Pid order, so `watch squeal ps` keeps each orphan in its place (a stable sort).
    let mut entries: Vec<(f64, Vec<PsFlag>)> = by_pid.iter().map(|(p, f)| (p, f.clone())).collect();
    entries.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    entries
        .into_iter()
        .map(|(pid, flags)| {
            let row = table.get(pid).or_else(|| host.get(pid));
            PsOrphan {
                pid,
                comm: row.map(|r| r.comm.clone()).unwrap_or_default(),
                started_at: row.and_then(|r| c.start_of(r)),
                flags,
            }
        })
        .collect()
}

/// D7 `orphan-test-process`: a mark no live daemon's token owns, on both readings at least a
/// second apart, by the same process, at least a minute old at the first (014-28).
fn orphan_test_processes(c: &FlagContext<'_, '_>) -> Vec<(f64, String)> {
    let model = c.model;
    if !model.source.reads_marks() {
        return Vec::new();
    }
    for d in model.discovery.daemons.iter().filter(|d| !d.is_native()) {
        let pid = d.row.pid;
        let unread = [&model.first, &model.second]
            .iter()
            .any(|r| r.work.get(pid).and_then(|w| w.token.as_ref()).is_none());
        if unread {
            c.name(
                "flag orphan-test-process",
                format!(
                    "the token of daemon {} is unread, so a mark may be its",
                    pid_text(pid)
                ),
            );
            return Vec::new();
        }
    }
    let window_ms = model.second.sample.at_ms - model.first.sample.at_ms;
    if window_ms < ORPHAN_WINDOW_MS {
        c.name(
            "flag orphan-test-process",
            format!(
                "the samples are {} ms apart, under 1 s",
                pid_text(math_round(window_ms))
            ),
        );
        return Vec::new();
    }
    let before = &model.first.attribution.unowned;
    let mut found = Vec::new();
    for u in &model.second.attribution.unowned {
        let pid = u.pid;
        // `new Map(...)`: the last entry of a pid stands.
        let mark_before = before.iter().rev().find(|b| b.pid == pid).map(|b| &b.mark);
        let a = model.first.sample.table.get(pid);
        let b = model.second.sample.table.get(pid);
        let Some(a) = a.filter(|a| {
            mark_before == Some(&u.mark) && b.is_some_and(|b| b.start_ticks == a.start_ticks)
        }) else {
            continue;
        };
        let age = c.age_of(a);
        match age {
            // `age < ORPHAN_AGE_MS` is false for `NaN`.
            Some(age) if age.partial_cmp(&ORPHAN_AGE_MS) != Some(Less) => {}
            _ => {
                let why = match age {
                    None => NO_BOOT.to_owned(),
                    Some(age) => format!(
                        "process {}'s mark names no live daemon, but it is {} old, under {} s",
                        pid_text(pid),
                        sentence_duration(age),
                        pid_text(ORPHAN_AGE_MS / 1000.0)
                    ),
                };
                c.name("flag orphan-test-process", why);
                continue;
            }
        }
        let token = u.mark.split(':').next().unwrap_or_default();
        found.push((
            pid,
            format!("its mark's token {token} names no live daemon, on both samples"),
        ));
    }
    found
}
