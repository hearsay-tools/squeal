//! `work.ts` (spec 014 D3): what a daemon's store says of it, without the daemon. Each store is
//! read once, through `squeal_store::read_only` (the read that creates no file), in one read
//! transaction; a meta value of a format this release does not know reads as `None`, and
//! `unknown` names it. D2's phase table (`phaseOn` in `discover.ts`) reads the result.

use std::path::Path;

use rusqlite::Connection;
use squeal_json::{JsString, Value};
use squeal_store::read_only::{ReadOnlyRefusal, ReadOnlyStore, open_read_only};

use crate::model::discover::{FoundDaemon, own_start_on};
use crate::model::pids::PidMap;
use crate::model::settings::{DaemonSettings, settings_of};
use crate::model::sql::{Row, all, get, json_parse, number_of, text_of};
use crate::model::types::{PsCheckpoint, PsTier, PsUnknown};
use crate::{ProcessTable, PsSource};

/// A WAL reader waits only for a writer's recovery: a busy store is unknown, not waited on.
const BUSY_TIMEOUT_MS: u32 = 100;
const UNKNOWN: &str = "has a format this release does not know";

/// `DaemonRecord`: the daemon fields of a worktree row.
#[derive(Debug, Clone, PartialEq)]
pub struct DaemonRecord {
    pub socket_path: String,
    pub started_at: f64,
    pub heartbeat_at: f64,
    pub heartbeat_interval_ms: f64,
    pub squeal_version: String,
    /// The `daemon-token:` meta row's, a JavaScript string (review wave-3b B2).
    pub token: Option<JsString>,
}

/// `HarnessProcess`: a consumer's harness, as its `harnessProcess` slot records it.
#[derive(Debug, Clone, PartialEq)]
pub struct HarnessProcess {
    pub pid: f64,
    pub start_time: f64,
    pub pid_namespace: JsString,
}

/// `ConsumerState`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConsumerState {
    pub session_id: String,
    pub agent_id: String,
    pub harness: Option<HarnessProcess>,
    /// By the process table and the PID namespace; `None` when unknown.
    pub alive: Option<bool>,
    pub version: Option<JsString>,
}

/// `DaemonWork["lastUse"]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LastUse {
    pub used_at: f64,
    pub active_at: f64,
}

/// `DaemonWork`.
#[derive(Debug, Clone, PartialEq)]
pub struct DaemonWork {
    pub record: Option<DaemonRecord>,
    pub recorded_started_at: Option<f64>,
    pub token: Option<JsString>,
    pub pending: f64,
    pub running: f64,
    pub tiers: Vec<PsTier>,
    pub checkpoints: Vec<PsCheckpoint>,
    pub consumers: Vec<ConsumerState>,
    pub departed_at: Option<f64>,
    pub slow_waiting: Option<bool>,
    pub last_use: Option<LastUse>,
    pub settings: DaemonSettings,
}

/// `ReadWork`'s result.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkReading {
    pub work: PidMap<DaemonWork>,
    pub unknown: Vec<PsUnknown>,
}

/// `DaemonPhase`.
pub fn phase_text(phase: Phase) -> &'static str {
    match phase {
        Phase::Starting => "starting",
        Phase::Serving => "serving",
        Phase::Stopping => "stopping",
        Phase::Waiting => "waiting",
        Phase::Unknown => "unknown",
    }
}

/// `DaemonPhase`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Starting,
    Serving,
    Stopping,
    Waiting,
    Unknown,
}

/// `heartbeatFresh`: the heartbeat is no older than two intervals.
pub fn heartbeat_fresh(record: &DaemonRecord, now: f64) -> bool {
    now - record.heartbeat_at <= 2.0 * record.heartbeat_interval_ms
}

/// `phaseOn(source)`: D2's phase table, a row's start read by `ownStartOn`.
pub fn phase_on(source: &dyn PsSource) -> impl Fn(&FoundDaemon, Option<&DaemonWork>, f64) -> Phase {
    let own_start = own_start_on(source);
    move |daemon, work, now| {
        if daemon.holds_lock == Some(false) {
            return Phase::Waiting;
        }
        // The lifetime flock belongs to the clone, not to any one worktree's heartbeat.
        if daemon.is_native() {
            return if daemon.holds_lock == Some(true) {
                Phase::Serving
            } else {
                Phase::Unknown
            };
        }
        let Some(work) = work else {
            return Phase::Unknown;
        };
        let record = work.record.as_ref();
        if daemon.holds_lock.is_none() {
            let fresh = record.is_some_and(|r| heartbeat_fresh(r, now));
            let own = record.and_then(|r| own_start(daemon, r.started_at)) == Some(true);
            return if fresh && own {
                Phase::Serving
            } else {
                Phase::Unknown
            };
        }
        let Some(recorded) = work.recorded_started_at else {
            return Phase::Starting;
        };
        match own_start(daemon, recorded) {
            None => Phase::Unknown,
            Some(false) => Phase::Starting,
            Some(true) if record.is_none() => Phase::Stopping,
            Some(true) => Phase::Serving,
        }
    }
}

/// `statIn(table)`: a pid's row as `harnessAlive` reads a stat.
fn harness_alive(
    h: &HarnessProcess,
    namespace: Option<&str>,
    table: &ProcessTable,
) -> Option<bool> {
    let namespace = namespace?;
    if h.pid_namespace != namespace {
        return None;
    }
    Some(table.get(h.pid).is_some_and(|row| {
        row.start_ticks == h.start_time && row.state.as_ref().is_none_or(|s| s != "Z")
    }))
}

/// `toHarness`.
pub fn to_harness(value: &Value) -> Option<HarnessProcess> {
    let o = value.as_object()?;
    Some(HarnessProcess {
        pid: o.get("pid").and_then(number_of)?,
        start_time: o.get("startTime").and_then(number_of)?,
        pid_namespace: o.get("pidNamespace").and_then(text_of)?,
    })
}

/// Whether a recorded process lives, as a harness process is judged (C8).
pub fn alive_in<'t>(
    table: &'t ProcessTable,
    namespace: Option<&str>,
) -> impl Fn(Option<&HarnessProcess>) -> Option<bool> + 't {
    let namespace = namespace.map(str::to_owned);
    move |p| p.and_then(|p| harness_alive(p, namespace.as_deref(), table))
}

/// `openReadOnly`'s text for a refusal.
pub fn refusal_text(path: &str, refusal: &ReadOnlyRefusal) -> String {
    match refusal {
        ReadOnlyRefusal::WalWithoutShm => format!(
            "its store {path} has a WAL whose commits cannot be read without creating its -shm"
        ),
        ReadOnlyRefusal::Schema(v) => format!(
            "its store {path} is at schema {}, which has no tables yet",
            squeal_json::number(*v)
        ),
        ReadOnlyRefusal::Unreadable(m) => format!("its store {path} cannot be read: {m}"),
    }
}

/// `openReadOnly(path)`.
pub fn open_store(path: &str) -> Result<ReadOnlyStore, String> {
    open_read_only(Path::new(path), BUSY_TIMEOUT_MS).map_err(|r| refusal_text(path, &r))
}

/// `readWork`.
pub fn read_work(
    source: &dyn PsSource,
    table: &ProcessTable,
    daemons: &[FoundDaemon],
) -> WorkReading {
    let mut work = PidMap::new();
    let mut unknown = Vec::new();
    let namespace = source.pid_namespace();
    let own_start = own_start_on(source);
    let pid_text = |d: &FoundDaemon| squeal_json::number(d.row.pid);
    for (path, group) in by_store(daemons) {
        let store = match open_store(&path) {
            Ok(store) => store,
            Err(why) => {
                for d in group {
                    unknown.push(PsUnknown::new(format!("daemon {} work", pid_text(d)), &why));
                }
                continue;
            }
        };
        let db = store.connection();
        let mut read: PidMap<DaemonWork> = PidMap::new();
        let mut named: Vec<PsUnknown> = Vec::new();
        let mut runs: Option<Vec<Row>> = None;
        let _ = db.execute_batch("BEGIN");
        for d in &group {
            let reader = Reader {
                db,
                d,
                table,
                namespace: namespace.as_deref(),
                own_start: &own_start,
            };
            match reader.read(&mut runs, &mut named) {
                Ok(w) => read.insert(d.row.pid, w),
                Err(e) => named.push(PsUnknown::new(
                    format!("daemon {} work", pid_text(d)),
                    format!("its store {path} cannot be read: {e}"),
                )),
            }
        }
        let _ = db.execute_batch("COMMIT");
        let changed = store.changed();
        store.close();
        if changed {
            let why = format!("its store {path} changed while it was read without its WAL");
            for d in group {
                unknown.push(PsUnknown::new(format!("daemon {} work", pid_text(d)), &why));
            }
            continue;
        }
        for (pid, w) in read.iter() {
            work.insert(pid, w.clone());
        }
        unknown.extend(named);
    }
    WorkReading { work, unknown }
}

/// `byStore`: the daemons whose row is their own, by store.
fn by_store(daemons: &[FoundDaemon]) -> Vec<(String, Vec<&FoundDaemon>)> {
    let mut stores: Vec<(String, Vec<&FoundDaemon>)> = Vec::new();
    for d in daemons {
        let Some(path) = &d.store_path else { continue };
        // A clone id is not a worktrees.id. Never borrow a legacy owner's records.
        if d.is_native() || d.worktree_id.is_none() || d.holds_lock == Some(false) {
            continue;
        }
        match stores.iter_mut().find(|(p, _)| p == path) {
            Some((_, group)) => group.push(d),
            None => stores.push((path.clone(), vec![d])),
        }
    }
    stores
}

#[path = "work_reader.rs"]
mod reader;
pub(super) use reader::PENDING;
use reader::*;
