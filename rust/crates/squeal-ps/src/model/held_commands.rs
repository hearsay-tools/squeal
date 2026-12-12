//! `held-commands.ts` (spec 030 D6.1, row 030-05): the `squeal exec` and `squeal hold`
//! commands that run now. Each store in view (the daemons' and the current repository's) is read
//! once, read-only, for its `commandHold` entries; each local command's live exec mark adds its
//! host permit, or stands alone as a hold with no store.

use std::cmp::Ordering;
use std::path::Path;

use rusqlite::types::Value as Sql;
use squeal_json::JsString;
use squeal_keys::js::compare_utf16;

use crate::model::command_holds::{CommandHoldEntry, ExecMark, exec_marks_in, parse_command_holds};
use crate::model::discover::{FoundDaemon, store_path_of};
use crate::model::measure::{ProcessCost, below, sum_costs};
use crate::model::path::join;
use crate::model::pids::{PidMap, PidSet};
use crate::model::reads::{names, pool_dirs};
use crate::model::sql::{Row, all};
use crate::model::types::{PsPlaces, PsUnknown};
use crate::model::work::{HarnessProcess, alive_in, open_store};
use crate::{LockEntry, ProcessTable, PsSource};

/// `WORKTREE_META_ROWS.commandHold.prefix`.
const COMMAND_HOLD: &str = "command-hold:";
/// The exclusive upper bound of every `commandHold` key (`:` + 1).
const AFTER_COMMAND_HOLD: &str = "command-hold;";

/// `HeldCommandModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct HeldCommandModel {
    pub root: Option<String>,
    /// A store row's key's id, or an exec mark's `worktreeId`, which may hold a lone surrogate.
    pub worktree_id: Option<JsString>,
    pub common_dir: Option<String>,
    pub command: JsString,
    pub placement: Option<String>,
    pub remote_machine_id: Option<JsString>,
    pub wrapper_pid: Option<f64>,
    pub child_pid: Option<f64>,
    pub until: Option<f64>,
    pub permit_index: Option<f64>,
    pub pids: Vec<f64>,
}

/// `HeldReading`.
#[derive(Debug, Clone, PartialEq)]
pub struct HeldReading {
    pub held: Vec<HeldCommandModel>,
    pub unknown: Vec<PsUnknown>,
}

/// `PsHeldCommand`: a held command's shape at `now`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsHeldCommand {
    pub root: Option<String>,
    pub worktree_id: Option<JsString>,
    pub command: JsString,
    pub placement: Option<String>,
    pub remote_machine_id: Option<JsString>,
    pub pid: Option<f64>,
    pub wrapper_pid: Option<f64>,
    pub cpu_pct: Option<f64>,
    pub private_bytes: Option<f64>,
    pub swap_bytes: Option<f64>,
    pub permit_index: Option<f64>,
    pub until: Option<f64>,
    pub remaining_ms: Option<f64>,
}

struct Known {
    root: String,
    common_dir: String,
}

/// `readHeldCommands(source, places, table, daemons, now)`.
pub fn read_held_commands(
    source: &dyn PsSource,
    places: &PsPlaces,
    table: &ProcessTable,
    daemons: &[FoundDaemon],
    now: f64,
) -> HeldReading {
    let mut unknown = Vec::new();
    let mut roots: Vec<(String, Known)> = Vec::new();
    let mut held = Vec::new();
    let alive = alive_in(table, source.pid_namespace().as_deref());
    for common_dir in common_dirs_of(places, daemons) {
        let read = match read_store(&common_dir) {
            Ok(read) => read,
            Err(why) => {
                unknown.push(PsUnknown::new(
                    format!("held commands of {common_dir}"),
                    why,
                ));
                continue;
            }
        };
        for (id, root) in &read.roots {
            let known = Known {
                root: root.clone(),
                common_dir: common_dir.clone(),
            };
            match roots.iter_mut().find(|(k, _)| k == id) {
                Some(slot) => slot.1 = known,
                None => roots.push((id.clone(), known)),
            }
        }
        for (worktree_id, entry) in read.entries {
            let Some(live) = live_pids(&entry, &alive, now) else {
                continue;
            };
            let root = read
                .roots
                .iter()
                .rev()
                .find(|(id, _)| *id == worktree_id)
                .map(|(_, r)| r.clone());
            held.push(HeldCommandModel {
                root,
                worktree_id: Some(JsString::from(worktree_id.as_str())),
                common_dir: Some(common_dir.clone()),
                command: entry.command.clone(),
                placement: entry.placement.clone(),
                remote_machine_id: entry.remote_machine_id.clone(),
                wrapper_pid: entry.wrapper.as_ref().map(|p| p.pid),
                child_pid: entry.child.as_ref().map(|p| p.pid),
                until: Some(entry.until),
                permit_index: None,
                pids: below(table, &live),
            });
        }
    }
    for exec in exec_marks(places, now) {
        add_mark(&mut held, exec, &roots, table);
    }
    // `Array.prototype.sort` is stable, as `sort_by` is.
    held.sort_by(|a, b| {
        by_root(a.root.as_deref(), b.root.as_deref()).then_with(|| {
            let d = pid_of(a) - pid_of(b);
            d.partial_cmp(&0.0).unwrap_or(Ordering::Equal)
        })
    });
    HeldReading { held, unknown }
}

/// `livePids`: the processes that live, the wrapper's then the command's; `None` when it holds
/// nothing (every recorded process gone, or its bound passed).
fn live_pids(
    entry: &CommandHoldEntry,
    alive: &dyn Fn(Option<&HarnessProcess>) -> Option<bool>,
    now: f64,
) -> Option<Vec<f64>> {
    if entry.until <= now {
        return None;
    }
    let recorded: Vec<&HarnessProcess> = [&entry.wrapper, &entry.child]
        .into_iter()
        .flatten()
        .collect();
    let states: Vec<Option<bool>> = recorded.iter().map(|p| alive(Some(p))).collect();
    if !states.is_empty() && states.iter().all(|s| *s == Some(false)) {
        return None;
    }
    Some(
        recorded
            .iter()
            .zip(&states)
            .filter(|(_, s)| **s == Some(true))
            .map(|(p, _)| p.pid)
            .collect(),
    )
}

/// `addMark`: the holder's entry gains its permit, or the mark stands alone.
fn add_mark(
    held: &mut Vec<HeldCommandModel>,
    exec: ExecMark,
    roots: &[(String, Known)],
    table: &ProcessTable,
) {
    if let Some(entry) = held.iter_mut().find(|h| h.wrapper_pid == Some(exec.pid)) {
        entry.permit_index = exec.permit_index;
        return;
    }
    let known = roots
        .iter()
        .find(|(id, _)| exec.worktree_id == *id.as_str())
        .map(|(_, k)| k);
    held.push(HeldCommandModel {
        root: known.map(|k| k.root.clone()),
        common_dir: known.map(|k| k.common_dir.clone()),
        worktree_id: Some(exec.worktree_id),
        command: exec.command,
        // D5: only a local command takes a host permit and writes a mark.
        placement: Some("local".to_owned()),
        remote_machine_id: None,
        wrapper_pid: Some(exec.pid),
        child_pid: None,
        until: None,
        permit_index: exec.permit_index,
        pids: if table.contains(exec.pid) {
            below(table, &[exec.pid])
        } else {
            Vec::new()
        },
    });
}

/// `byRoot`: path order (`compare`, UTF-16), an unknown root last.
fn by_root(a: Option<&str>, b: Option<&str>) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => compare_utf16(a, b),
        (a, b) => a.is_none().cmp(&b.is_none()),
    }
}

/// `pidOf`: the command's pid, else its wrapper's, else 0.
fn pid_of(h: &HeldCommandModel) -> f64 {
    h.child_pid.or(h.wrapper_pid).unwrap_or(0.0)
}

/// `withPermits(held, source, places, readings)`: the `pool.<i>.lock` each holds in either
/// `/proc/locks` reading; without a holder in them, the mark's index stands.
pub fn with_permits(
    held: &[HeldCommandModel],
    source: &dyn PsSource,
    places: &PsPlaces,
    readings: &[Option<Vec<LockEntry>>],
) -> Vec<HeldCommandModel> {
    if held.is_empty() {
        return Vec::new();
    }
    let mut holders: Vec<(String, PidSet)> = Vec::new();
    for lock in readings.iter().flatten().flatten() {
        let Some(pid) = lock.pid else { continue };
        if lock.blocked || lock.access.as_str() != "write" {
            continue;
        }
        match holders.iter_mut().find(|(file, _)| *file == lock.file) {
            Some((_, pids)) => {
                pids.insert(pid);
            }
            None => {
                let mut pids = PidSet::new();
                pids.insert(pid);
                holders.push((lock.file.clone(), pids));
            }
        }
    }
    let mut permit_of: PidMap<f64> = PidMap::new();
    for dir in pool_dirs(places) {
        for name in names(&dir) {
            let Some(index) = pool_permit(&name) else {
                continue;
            };
            let Some(key) = source.file_key(Path::new(&join(&[&dir, &name]))) else {
                continue;
            };
            if let Some((_, pids)) = holders.iter().find(|(file, _)| *file == key) {
                for pid in pids.to_vec() {
                    permit_of.insert(pid, squeal_keys::js_number::string_to_number(index));
                }
            }
        }
    }
    held.iter()
        .map(|h| {
            let index = h.pids.iter().find_map(|pid| permit_of.get(*pid).copied());
            let mut h = h.clone();
            if index.is_some() {
                h.permit_index = index;
            }
            h
        })
        .collect()
}

/// `/^pool\.(\d+)\.lock$/`'s index.
fn pool_permit(name: &str) -> Option<&str> {
    let digits = name.strip_prefix("pool.")?.strip_suffix(".lock")?;
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then_some(digits)
}

/// `heldPids(held)`: every held command's processes.
pub fn held_pids(held: &[HeldCommandModel]) -> PidSet {
    held.iter().flat_map(|h| h.pids.iter().copied()).collect()
}

/// `measuredPids(held)`: the local commands' processes, each once.
pub fn measured_pids(held: &[HeldCommandModel]) -> Vec<f64> {
    held.iter()
        .filter(|h| h.placement.as_deref() != Some("remote"))
        .flat_map(|h| h.pids.iter().copied())
        .collect::<PidSet>()
        .to_vec()
}

/// `heldShape(held, costOf, now)`: its costs over the window, none for a remote one.
pub fn held_shape(
    held: &HeldCommandModel,
    cost_of: &dyn Fn(f64) -> Option<ProcessCost>,
    now: f64,
) -> PsHeldCommand {
    let costs: Vec<ProcessCost> = if held.placement.as_deref() == Some("remote") {
        Vec::new()
    } else {
        held.pids.iter().filter_map(|pid| cost_of(*pid)).collect()
    };
    // No cost read is unknown, never 0 (spec 014 D8).
    let sum = (!costs.is_empty()).then(|| sum_costs(&costs.iter().collect::<Vec<_>>()));
    PsHeldCommand {
        root: held.root.clone(),
        worktree_id: held.worktree_id.clone(),
        command: held.command.clone(),
        placement: held.placement.clone(),
        remote_machine_id: held.remote_machine_id.clone(),
        pid: held.child_pid.or(held.wrapper_pid),
        wrapper_pid: held.wrapper_pid,
        cpu_pct: sum.as_ref().and_then(|s| s.cpu_pct),
        private_bytes: sum.as_ref().and_then(|s| s.private_bytes),
        swap_bytes: sum.as_ref().and_then(|s| s.swap_bytes),
        permit_index: held.permit_index,
        until: held.until,
        remaining_ms: held.until.map(|u| crate::js::max_zero(u - now)),
    }
}

#[path = "held_store.rs"]
mod store;
use store::*;
