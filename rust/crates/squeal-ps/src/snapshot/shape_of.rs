//! `snapshot-shape.ts` (spec 014 D1, D8): the shape of one snapshot, from what its window read
//! and the flags found. The current repository comes first, the others by path; a repository's
//! daemons by root, then pid. `--repo` keeps the current one's daemons, processes, flags and
//! socket files.

use std::cell::OnceCell;
use std::cmp::Ordering;

use crate::js::basename;
use crate::model::held_commands::{held_shape, measured_pids};
use crate::model::host::{PsHost, cpu_share, memory_share};
use crate::model::measure::{CostSum, ProcessCost, sum_costs};
use crate::model::path::join;
use crate::model::pids::{PidMap, PidSet};
use crate::model::reads::names;
use crate::model::types::PsUnknown;
use crate::model::work::phase_on;
use crate::model::worktrees::ServedWorktree;

use super::flags_files::{lock_file_worktree_id, socket_worktree_id};
use super::model::{FlagFindings, PsModel};
use super::shape::{PsDaemon, PsRepository, PsSnapshot, PsSqueal, PsTestProcess};
use super::shape_daemons::{Daemons, costs_of};
use super::unknown::unknown_of;

/// `WindowRead`: what the window read, beside the model the flags take.
pub struct WindowRead<'a> {
    pub model: PsModel<'a>,
    pub host: PsHost,
    pub costs: PidMap<ProcessCost>,
    /// What each native daemon serves (032-1095).
    pub served: PidMap<Vec<ServedWorktree>>,
    pub boot_time: Option<f64>,
    pub unknown: Vec<PsUnknown>,
}

/// `ShapeOptions`.
#[derive(Debug, Clone, Copy)]
pub struct ShapeOptions {
    pub full: bool,
    pub repo: bool,
}

/// `byPath`: code-unit order; an unknown path comes last.
fn by_path(a: Option<&str>, b: Option<&str>) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => squeal_keys::js::compare_utf16(a, b),
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
    }
}

/// `shapeOf(read, findings, options)`, without the parts `takeSnapshot` adds (checkouts, store
/// processes, containers): those fields are empty here.
pub fn shape_of(r: &WindowRead<'_>, findings: &FlagFindings, o: ShapeOptions) -> PsSnapshot {
    let model = &r.model;
    let (first, second) = (&model.first, &model.second);
    let costs = &r.costs;
    let ticks = model.source.clock_ticks();
    let shaper = Daemons {
        r,
        findings,
        full: o.full,
        phase: phase_on(model.source),
        ticks,
        machines: OnceCell::new(),
    };
    let total_of = |daemons: &[PsDaemon]| sum_costs(&costs_of(costs, &shaper.pids_of(daemons)));

    let current = model.places.common_dir.as_deref();
    let mut blocks: Vec<(Option<&str>, Vec<PsDaemon>)> = Vec::new();
    for d in &model.discovery.daemons {
        let dir = d.common_dir.as_deref();
        let shaped = shaper.daemon_of(d);
        match blocks.iter_mut().find(|(c, _)| *c == dir) {
            Some((_, group)) => group.push(shaped),
            None => blocks.push((dir, vec![shaped])),
        }
    }
    let mut repositories: Vec<PsRepository> = blocks
        .into_iter()
        .map(|(common_dir, mut daemons)| {
            let total = total_of(&daemons);
            daemons.sort_by(|a, b| {
                by_path(a.root.as_deref(), b.root.as_deref())
                    .then_with(|| a.pid.partial_cmp(&b.pid).unwrap_or(Ordering::Equal))
            });
            PsRepository {
                common_dir: common_dir.map(str::to_owned),
                current: common_dir.is_some() && common_dir == current,
                cpu_pct: total.cpu_pct,
                private_bytes: total.private_bytes,
                swap_bytes: total.swap_bytes,
                skipped: total.skipped,
                daemons,
            }
        })
        .filter(|repository| !o.repo || repository.current)
        .collect();
    repositories.sort_by(|a, b| {
        b.current
            .cmp(&a.current)
            .then_with(|| by_path(a.common_dir.as_deref(), b.common_dir.as_deref()))
    });

    let daemons: Vec<&PsDaemon> = repositories.iter().flat_map(|r| &r.daemons).collect();
    let processes: Vec<&PsTestProcess> = daemons.iter().flat_map(|d| &d.processes).collect();
    let ids: Option<Vec<String>> = o
        .repo
        .then(|| current.map_or_else(Vec::new, worktree_ids_of));
    let has_id = |id: &str| ids.as_ref().is_some_and(|ids| ids.iter().any(|i| i == id));
    let held: Vec<_> = model
        .held_commands
        .iter()
        .filter(|h| {
            ids.is_none()
                || (current.is_some() && h.common_dir.as_deref() == current)
                || h.worktree_id
                    .as_ref()
                    .is_some_and(|id| id.as_str().is_some_and(&has_id))
        })
        .cloned()
        .collect();
    let owned: Vec<PsDaemon> = daemons.iter().map(|d| (*d).clone()).collect();
    let mut pids: PidSet = shaper.pids_of(&owned).into_iter().collect();
    for pid in measured_pids(&held) {
        pids.insert(pid);
    }
    let pids = pids.to_vec();
    let total: CostSum = sum_costs(&costs_of(costs, &pids));
    // The clone id is a socket key only, never a held command’s worktree.
    let clone_id = current
        .filter(|_| o.repo)
        .map(squeal_store::layout::clone_id_of);
    let files: Vec<_> = findings
        .files
        .iter()
        .filter(|f| {
            ids.is_none()
                || socket_worktree_id(basename(&f.path))
                    .is_some_and(|id| has_id(id) || Some(id) == clone_id.as_deref())
        })
        .cloned()
        .collect();
    let orphans = if o.repo {
        Vec::new()
    } else {
        findings.orphans.clone()
    };
    let mut kept = PidSet::new();
    for d in &daemons {
        kept.insert(d.pid);
        for p in &d.processes {
            kept.insert(p.pid);
        }
    }
    let flags = daemons.iter().map(|d| d.flags.len()).sum::<usize>()
        + processes.iter().map(|p| p.flags.len()).sum::<usize>()
        + orphans.iter().map(|p| p.flags.len()).sum::<usize>()
        + files.len();
    let squeal = PsSqueal {
        daemons: daemons.len() as f64,
        test_processes: processes.len() as f64,
        cpu_pct: total.cpu_pct,
        cpu_share: cpu_share(total.cpu_pct, &first.sample, &second.sample, ticks),
        private_bytes: total.private_bytes,
        memory_share: memory_share(total.private_bytes, &r.host),
        swap_bytes: total.swap_bytes,
        skipped: total.skipped,
        pool: model.pool.pool.clone(),
    };
    let held_commands = held
        .iter()
        .map(|h| held_shape(h, &|pid| costs.get(pid).cloned(), model.now))
        .collect();
    let mut shape = PsSnapshot {
        at: model.now,
        sample_ms: crate::js::math_round(second.sample.at_ms - first.sample.at_ms),
        platform: model.source.platform().as_str(),
        memory: model.source.memory_kind().as_str(),
        host: r.host.clone(),
        squeal,
        repositories,
        held_commands,
        orphans,
        files,
        unflagged_files: o.full.then(|| findings.unflagged.clone()),
        flags: flags as f64,
        unknown: Vec::new(),
        checkouts: Vec::new(),
        store_processes: Vec::new(),
        containers: None,
    };
    let named: Vec<PsUnknown> = r
        .unknown
        .iter()
        .chain(&findings.unknown)
        .filter(|u| !o.repo || of_kept(&u.what, &kept))
        .cloned()
        .collect();
    let covered: Vec<(f64, Option<&ProcessCost>)> =
        pids.iter().map(|p| (*p, costs.get(*p))).collect();
    shape.unknown = unknown_of(&shape, &named, &covered);
    shape
}

/// Worktree locks name legacy sockets. The native socket is keyed by the clone.
fn worktree_ids_of(common_dir: &str) -> Vec<String> {
    names(&join(&[common_dir, "squeal", "locks"]))
        .iter()
        .filter_map(|n| lock_file_worktree_id(n).map(str::to_owned))
        .collect()
}

/// `ofKept`: an unknown that names a daemon or process `--repo` dropped is not the current
/// repository's: `/^(?:daemon|process) (\d+)\b/`.
fn of_kept(what: &str, kept: &PidSet) -> bool {
    let Some(rest) = what
        .strip_prefix("daemon ")
        .or_else(|| what.strip_prefix("process "))
    else {
        return true;
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let after = rest.as_bytes().get(digits);
    if digits == 0 || after.is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_') {
        return true;
    }
    kept.contains(crate::js::string_to_number(&rest[..digits]))
}
