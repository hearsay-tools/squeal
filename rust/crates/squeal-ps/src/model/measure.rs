//! `measure.ts` (spec 014 D4): what each process costs over the window of two samples, and the
//! sums of those costs. The rules are TypeScript's comment, kept there; this is its port.

use crate::js::{le, lt, max_zero};
use crate::model::pids::{PidMap, PidSet};
use crate::types::{HostReading, ProcessRow, TableError};
use crate::{ProcessTable, PsSource, ticks_to_ms};

/// `Sample`: one read of the window's two.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    /// A monotonic clock's ms (`performance.now()`): the window is the difference.
    pub at_ms: f64,
    pub table: ProcessTable,
    /// The host files read with the table; `None` where none were.
    pub host: Option<HostReading>,
}

/// `ProcessCost`.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessCost {
    pub cpu_pct: Option<f64>,
    pub cpu_ms: f64,
    pub private_bytes: Option<f64>,
    pub swap_bytes: Option<f64>,
    pub reaped_by: Option<f64>,
    pub reaper_unknown: bool,
    pub left: bool,
    pub child_cpu_unread: bool,
}

/// `PsSkipped`: what each sum leaves out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skipped {
    pub cpu_pct: f64,
    pub private_bytes: f64,
    pub swap_bytes: f64,
}

/// `CostSum`.
#[derive(Debug, Clone, PartialEq)]
pub struct CostSum {
    pub cpu_pct: Option<f64>,
    pub cpu_ms: f64,
    pub private_bytes: Option<f64>,
    pub swap_bytes: Option<f64>,
    pub skipped: Skipped,
}

/// `takeSample`: one table read and the host's files, at the middle of the read on the
/// monotonic clock `now_ms` (`performance.now`, injected).
pub fn take_sample(
    source: &dyn PsSource,
    pids: Option<&[f64]>,
    since: Option<&ProcessTable>,
    now_ms: &mut dyn FnMut() -> f64,
) -> Result<Sample, TableError> {
    let before = now_ms();
    let table = source.process_table(pids, since)?;
    let host = source.host();
    let after = now_ms();
    Ok(Sample {
        at_ms: (before + after) / 2.0,
        table,
        host: Some(host),
    })
}

/// `below`: `pids` and every process below them in `table`.
pub fn below(table: &ProcessTable, pids: &[f64]) -> Vec<f64> {
    let mut children: PidMap<Vec<f64>> = PidMap::new();
    for row in table.iter() {
        if let Some(list) = children.get_mut(row.ppid) {
            list.push(row.pid);
        } else {
            children.insert(row.ppid, vec![row.pid]);
        }
    }
    let mut all = PidSet::new();
    let mut next: Vec<f64> = pids.to_vec();
    while let Some(pid) = next.pop() {
        if all.contains(pid) {
            continue;
        }
        all.insert(pid);
        next.extend(children.get(pid).into_iter().flatten().copied());
    }
    all.to_vec()
}

/// `measure`: each of `pids`' cost over the window from `first` to `second`.
pub fn measure(
    source: &dyn PsSource,
    first: &Sample,
    second: &Sample,
    pids: &[f64],
) -> PidMap<ProcessCost> {
    let window_ms = second.at_ms - first.at_ms;
    let clock_ticks = source.clock_ticks();
    let rows: PidSet = pids.iter().copied().collect();
    let tree = below(&first.table, pids);
    let in_tree: PidSet = tree.iter().copied().collect();
    let lived = |pid: f64| -> bool {
        match first.table.get(pid) {
            None => false,
            Some(before) => second
                .table
                .get(pid)
                .is_some_and(|after| after.start_ticks == before.start_ticks),
        }
    };
    let steps = (in_tree.len() + second.table.len()) as f64;
    let home_of = |pid: f64| -> Option<f64> {
        let mut p = Some(pid);
        let mut n = 0.0;
        while let Some(at) = p {
            if !(in_tree.contains(at) && n <= steps) {
                break;
            }
            if rows.contains(at) && lived(at) {
                return Some(at);
            }
            p = first.table.get(at).map(|r| r.ppid);
            n += 1.0;
        }
        None
    };
    let home_after = |pid: f64| -> Option<f64> {
        let mut p = Some(pid);
        let mut n = 0.0;
        while let Some(at) = p {
            if n > steps {
                break;
            }
            if lived(at) {
                return home_of(at);
            }
            let row = second.table.get(at)?;
            if rows.contains(at) && !first.table.contains(at) {
                return Some(at);
            }
            p = Some(row.ppid);
            n += 1.0;
        }
        None
    };

    let mut counted: PidMap<f64> = PidMap::new();
    let mut count = |home: Option<f64>, ticks: f64| {
        if let Some(home) = home {
            let had = counted.get(home).copied().unwrap_or(0.0);
            counted.insert(home, had + ticks);
        }
    };
    let mut ended_under: PidMap<Vec<&ProcessRow>> = PidMap::new();
    for &pid in &tree {
        let Some(before) = first.table.get(pid) else {
            continue;
        };
        if let Some(after) = second
            .table
            .get(pid)
            .filter(|after| after.start_ticks == before.start_ticks)
        {
            let home = home_of(pid);
            if !rows.contains(pid) {
                count(home, after.cpu_ticks - before.cpu_ticks);
            }
            count(
                home,
                after.child_ticks.unwrap_or(0.0) - before.child_ticks.unwrap_or(0.0),
            );
            continue;
        }
        let mut list = ended_under.get(before.ppid).cloned().unwrap_or_default();
        list.push(before);
        ended_under.insert(before.ppid, list);
    }
    let mut reaped_by: PidMap<f64> = PidMap::new();
    let mut unsure = PidSet::new();
    for (ppid, ended) in ended_under.iter() {
        let parent = first.table.get(ppid);
        let home = home_of(ppid);
        let (Some(parent), Some(home)) = (parent, home) else {
            continue;
        };
        let Some(parent_child_ticks) = parent.child_ticks else {
            continue;
        };
        let had = ended
            .iter()
            .fold(0.0, |n, p| n + p.cpu_ticks + p.child_ticks.unwrap_or(0.0));
        count(Some(home), -had);
        let later = second.table.get(ppid);
        let grew = later
            .and_then(|l| l.child_ticks)
            .map(|ticks| ticks - parent_child_ticks);
        let zombie = later.is_some_and(|l| l.state.as_ref().is_some_and(|s| s == "Z"));
        let waited = lived(ppid) && !zombie && grew.is_some_and(|g| g >= had);
        for p in ended {
            if waited {
                reaped_by.insert(p.pid, home);
            } else {
                unsure.insert(if rows.contains(p.pid) { p.pid } else { home });
            }
        }
    }
    for after in second.table.iter() {
        let pid = after.pid;
        if first
            .table
            .get(pid)
            .is_some_and(|b| b.start_ticks == after.start_ticks)
        {
            continue;
        }
        count(
            home_after(pid),
            after.cpu_ticks + after.child_ticks.unwrap_or(0.0),
        );
    }

    let mut costs = PidMap::new();
    for &pid in pids {
        let before = first.table.get(pid);
        let after = second.table.get(pid);
        let now = match before {
            None => after,
            Some(b) => after.filter(|a| a.start_ticks == b.start_ticks),
        };
        let Some(last) = now.or(before) else {
            continue;
        };
        let own = now.map(|n| n.cpu_ticks - before.map_or(n.cpu_ticks, |b| b.cpu_ticks));
        let ticks = match own {
            Some(own) if !lt(own, 0.0) => {
                Some(own + max_zero(counted.get(pid).copied().unwrap_or(0.0)))
            }
            _ => None,
        };
        let ended = now.is_none_or(|n| n.state.as_ref().is_some_and(|s| s == "Z"));
        let memory = if ended { None } else { source.memory(pid) };
        costs.insert(
            pid,
            ProcessCost {
                cpu_pct: match ticks {
                    Some(t) if !le(window_ms, 0.0) => {
                        Some((ticks_to_ms(t, clock_ticks) / window_ms) * 100.0)
                    }
                    _ => None,
                },
                cpu_ms: ticks_to_ms(last.cpu_ticks, clock_ticks),
                private_bytes: memory.map(|m| m.bytes),
                swap_bytes: memory.and_then(|m| m.swap_bytes),
                reaped_by: reaped_by.get(pid).copied(),
                reaper_unknown: unsure.contains(pid),
                left: ended,
                child_cpu_unread: ticks.is_some() && now.is_some_and(|n| n.child_ticks.is_none()),
            },
        );
    }
    costs
}

/// `sumCosts`: each value over the processes that have one, and what each sum leaves out.
pub fn sum_costs(costs: &[&ProcessCost]) -> CostSum {
    let sum = |value: &dyn Fn(&ProcessCost) -> Option<f64>,
               out: &dyn Fn(&ProcessCost) -> bool|
     -> (Option<f64>, f64) {
        let known: Vec<f64> = costs.iter().filter_map(|c| value(c)).collect();
        let skipped = costs.iter().filter(|c| out(c)).count() as f64;
        let total = if known.is_empty() && skipped > 0.0 {
            None
        } else {
            Some(known.iter().fold(0.0, |a, b| a + b))
        };
        (total, skipped)
    };
    let cpu = sum(&|c| c.cpu_pct, &|c| match c.cpu_pct {
        None => c.reaped_by.is_none(),
        Some(_) => c.reaper_unknown || c.child_cpu_unread,
    });
    let memory = sum(&|c| c.private_bytes, &|c| {
        c.private_bytes.is_none() && !c.left
    });
    let swap = sum(&|c| c.swap_bytes, &|c| c.swap_bytes.is_none() && !c.left);
    CostSum {
        cpu_pct: cpu.0,
        cpu_ms: costs.iter().fold(0.0, |a, c| a + c.cpu_ms),
        private_bytes: memory.0,
        swap_bytes: swap.0,
        skipped: Skipped {
            cpu_pct: cpu.1,
            private_bytes: memory.1,
            swap_bytes: swap.1,
        },
    }
}
