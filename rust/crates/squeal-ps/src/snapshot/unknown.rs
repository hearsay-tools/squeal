//! `snapshot-unknown.ts` (spec 014 D8): a value `ps` could not read is `null`, and `unknown`
//! names it, field by field, one entry per cause. The stages name what they could not read;
//! this names the rest. The rules are TypeScript's comment, kept there.

use crate::model::measure::ProcessCost;
use crate::model::types::PsUnknown;

use super::shape::{PsDaemon, PsSnapshot};

/// How many pids an entry lists before it says how many more.
const LISTED: usize = 10;

struct Named(Vec<PsUnknown>);

impl Named {
    fn has(&self, what: &str) -> bool {
        self.0.iter().any(|u| u.what == what)
    }

    /// Each `what` once, the first one kept.
    fn name(&mut self, what: impl Into<String>, why: impl Into<String>) {
        let what = what.into();
        if !self.has(&what) {
            self.0.push(PsUnknown::new(what, why));
        }
    }
}

type Entry<'c> = (f64, Option<&'c ProcessCost>);

/// `unknownOf({ shape, named, costs })`: `costs` holds each process the shape covers, its cost
/// `None` in neither sample, in the shape's order.
pub fn unknown_of(shape: &PsSnapshot, named: &[PsUnknown], costs: &[Entry<'_>]) -> Vec<PsUnknown> {
    let mut all = Named(Vec::new());
    for u in named {
        all.name(u.what.clone(), u.why.clone());
    }
    let (host, squeal) = (&shape.host, &shape.squeal);
    let cannot = "the source cannot read it on this host";
    if host.load.is_none() {
        all.name("host load", cannot);
    }
    if host.cpu_pressure.is_none() || host.memory_pressure.is_none() {
        all.name("host pressure", cannot);
    }
    if host.mem_total.is_none() || host.mem_available.is_none() {
        all.name("host memory", cannot);
    }
    if host.swap_total.is_none() || host.swap_used.is_none() {
        all.name("host swap", cannot);
    }
    if host.busy_cpu_pct.is_none() {
        all.name(
            "host busyCpuPct",
            "the host's CPU times cannot be read, or did not change over the window",
        );
    }
    if squeal.cpu_share.is_none() && squeal.cpu_pct.is_some() && host.busy_cpu_pct.is_some() {
        all.name(
            "squeal cpuShare",
            "the host's busy CPU over the window was none",
        );
    }
    if squeal.memory_share.is_none() && squeal.private_bytes.is_some() && host.mem_total.is_some() {
        all.name("squeal memoryShare", "the host's used memory reads none");
    }
    if squeal.pool.held.is_none() {
        all.name(
            "pool permits",
            "the lock holders cannot be read, so no daemon's permits are known",
        );
    }

    let seen_once: Vec<&Entry<'_>> = costs
        .iter()
        .filter(|(_, c)| c.is_none_or(|c| c.cpu_pct.is_none()))
        .collect();
    let reaped = seen_once
        .iter()
        .filter(|(_, c)| c.and_then(|c| c.reaped_by).is_some())
        .count();
    if !seen_once.is_empty() {
        all.name(
            "processes cpuPct",
            format!(
                "{} in one sample of the window only: {}{}",
                were(seen_once.len()),
                pids(&seen_once),
                waited_for(reaped, seen_once.len())
            ),
        );
    }
    let unsure = |c: &Option<&ProcessCost>| c.is_some_and(|c| c.reaper_unknown);
    let outside: Vec<&Entry<'_>> = seen_once
        .iter()
        .copied()
        .filter(|(_, c)| c.and_then(|c| c.reaped_by).is_none() && !unsure(c))
        .collect();
    let ended: Vec<&Entry<'_>> = costs
        .iter()
        .filter(|(_, c)| unsure(c) && c.is_some_and(|c| c.cpu_pct.is_none()))
        .collect();
    let holding: Vec<&Entry<'_>> = costs
        .iter()
        .filter(|(_, c)| unsure(c) && c.is_some_and(|c| c.cpu_pct.is_some()))
        .collect();
    let mut parts = Vec::new();
    if !outside.is_empty() {
        parts.push(format!(
            "{} in one sample only, which no process ps measures waited for: {}",
            counted(outside.len()),
            pids(&outside)
        ));
    }
    if !ended.is_empty() {
        parts.push(format!(
            "{} that ended {}: {}",
            counted(ended.len()),
            after_parent(ended.len()),
            pids(&ended)
        ));
    }
    if !holding.is_empty() {
        parts.push(format!(
            "processes below {} that ended {}: {}",
            counted(holding.len()),
            after_parent(2),
            pids(&holding)
        ));
    }
    if !parts.is_empty() {
        all.name(
            "squeal cpuPct",
            format!(
                "a lower bound: it leaves out the CPU in the window of {}",
                parts.join("; and of ")
            ),
        );
    }
    let no_memory: Vec<&Entry<'_>> = costs
        .iter()
        .filter(|(_, c)| c.is_none_or(|c| c.private_bytes.is_none()))
        .collect();
    let left: Vec<&Entry<'_>> = no_memory
        .iter()
        .copied()
        .filter(|(_, c)| c.is_some_and(|c| c.left))
        .collect();
    if !left.is_empty() {
        all.name(
            "processes privateBytes",
            format!(
                "{} ended in the window, so {} none: {}",
                counted(left.len()),
                if left.len() == 1 {
                    "it holds"
                } else {
                    "they hold"
                },
                pids(&left)
            ),
        );
    }
    let unread: Vec<&Entry<'_>> = no_memory
        .iter()
        .copied()
        .filter(|(_, c)| !c.is_some_and(|c| c.left))
        .collect();
    if !unread.is_empty() {
        all.name(
            "squeal privateBytes",
            format!(
                "a lower bound: it leaves out the memory of {} whose status could not be read: {}",
                counted(unread.len()),
                pids(&unread)
            ),
        );
    }
    let no_swap: Vec<&Entry<'_>> = costs
        .iter()
        .filter(|(_, c)| c.is_some_and(|c| c.private_bytes.is_some() && c.swap_bytes.is_none()))
        .collect();
    if !no_swap.is_empty() {
        let why = if shape.memory == "rss" {
            "the source reads no swap per process on this platform (D10)".to_owned()
        } else {
            format!(
                "{} show no swap: {}",
                counted(no_swap.len()),
                pids(&no_swap)
            )
        };
        all.name("processes swapBytes", why);
    }

    let daemons: Vec<&PsDaemon> = shape.repositories.iter().flat_map(|r| &r.daemons).collect();
    let no_start = daemons.iter().any(|d| d.started_at.is_none())
        || daemons
            .iter()
            .flat_map(|d| &d.processes)
            .any(|p| p.started_at.is_none());
    if no_start {
        all.name("processes startedAt", "the boot time cannot be read");
    }
    for d in &daemons {
        daemon_of(d, &mut all);
    }
    let elsewhere = daemons
        .iter()
        .flat_map(|d| &d.consumers)
        .filter(|c| c.harness_pid.is_some() && c.alive.is_none())
        .count();
    if elsewhere > 0 {
        let who = if elsewhere == 1 {
            "1 consumer's harness process is".to_owned()
        } else {
            format!("{elsewhere} consumers' harness processes are")
        };
        all.name("consumers alive", format!("{who} in another PID namespace"));
    }
    all.0
}

fn daemon_of(d: &PsDaemon, all: &mut Named) {
    let of = format!("daemon {}", squeal_json::number(d.pid));
    if d.worktree_id.is_none() {
        let why = if d.harness.as_deref() == Some("native") {
            "a native clone daemon can serve multiple worktrees"
        } else {
            "its lock file is not open and its root cannot be read"
        };
        all.name(format!("{of} worktreeId"), why);
    }
    if d.root.is_none() {
        all.name(format!("{of} root"), "its arguments name a relative root");
    }
    if d.version.is_none() {
        all.name(
            format!("{of} version"),
            "its script path names none, and its store records no daemon of its own",
        );
    }
    if d.work.pending.is_none() {
        let why = if d.harness.as_deref() == Some("native") {
            "a clone daemon has no single worktree record"
        } else if d.phase == "waiting" {
            "it waits for its lock, and its worktree's row is the holder's"
        } else {
            "its store cannot be found"
        };
        all.name(format!("{of} work"), why);
    } else if d.work.last_used_at.is_none() && !all.has(&format!("{of} work")) {
        all.name(
            format!("{of} lastUsedAt"),
            "its store records no last use of its own (D9)",
        );
    }
}

/// Of `once` processes seen once, `reaped` ended under an ancestor that counts their CPU.
fn waited_for(reaped: usize, once: usize) -> String {
    if reaped == 0 {
        return String::new();
    }
    let whom = if reaped < once {
        format!("{reaped} of them")
    } else if once == 1 {
        "it".to_owned()
    } else {
        "them".to_owned()
    };
    let their = if once == 1 { "its" } else { "their" };
    format!("; the ancestor that waited for {whom} counts {their} CPU")
}

/// Why no sample shows the process that waited for `n` processes that ended.
fn after_parent(n: usize) -> &'static str {
    if n == 1 {
        "after its parent did, or under one whose children's times grew too little, so no sample shows which process waited for it"
    } else {
        "after their parents did, or under ones whose children's times grew too little, so no sample shows which processes waited for them"
    }
}

fn counted(n: usize) -> String {
    if n == 1 {
        "1 process".to_owned()
    } else {
        format!("{n} processes")
    }
}

fn were(n: usize) -> String {
    format!("{} {}", counted(n), if n == 1 { "was" } else { "were" })
}

fn pids(entries: &[&Entry<'_>]) -> String {
    let listed: Vec<String> = entries
        .iter()
        .take(LISTED)
        .map(|(pid, _)| squeal_json::number(*pid))
        .collect();
    let more = entries.len() - listed.len();
    let tail = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    format!("pid {}{tail}", listed.join(", "))
}
