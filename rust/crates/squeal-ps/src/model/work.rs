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
    pub token: Option<String>,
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
    pub token: Option<String>,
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
        if d.worktree_id.is_none() || d.holds_lock == Some(false) {
            continue;
        }
        match stores.iter_mut().find(|(p, _)| p == path) {
            Some((_, group)) => group.push(d),
            None => stores.push((path.clone(), vec![d])),
        }
    }
    stores
}

const PENDING: &str = "SELECT pending, count(*) AS n FROM test_file_keys
  WHERE worktree_id = ? AND pending IS NOT NULL GROUP BY pending";
const OPEN_RUNS: &str = "SELECT worktree_id, id, test_files, checkpoint_id, started_at FROM runs
  WHERE end_state IS NULL ORDER BY started_at, rowid";
const OPEN_CHECKPOINTS: &str = "SELECT id, test_files, started_at FROM checkpoints
  WHERE worktree_id = ? AND completed_at IS NULL AND started_at >= ? ORDER BY started_at, rowid";
const CONSUMERS: &str = "SELECT session_id, agent_id FROM consumers
  WHERE worktree_id = ? ORDER BY session_id, agent_id";

/// What the `slowTier` row tells: whether slow work waits, and the files of the slow run.
struct Slow {
    waits: bool,
    running: Vec<JsString>,
}

/// `slowOf(toSlowActivity(v))`: `None` (unknown) for a format this release does not know.
fn slow_of(value: Option<&Value>) -> Option<Slow> {
    let none = || Slow {
        waits: false,
        running: Vec::new(),
    };
    let value = value?;
    if value.is_null() {
        return Some(none());
    }
    if !matches!(value, Value::Object(_) | Value::Array(_)) {
        return None;
    }
    let v = value.as_object();
    let field = |k: &str| v.and_then(|o| o.get(k));
    let kind = field("kind").and_then(Value::as_str);
    let waits_for = field("for").and_then(Value::as_str);
    if kind == Some("waiting")
        && waits_for.is_some_and(|w| ["fast", "idle", "slot", "pool", "load"].contains(&w))
    {
        return Some(Slow {
            waits: true,
            running: Vec::new(),
        });
    }
    if kind == Some("running")
        && let Some(path) = field("path").and_then(text_of)
        && field("since").and_then(number_of).is_some()
    {
        let paths: Vec<&Value> = field("paths")
            .and_then(Value::as_array)
            .map(|a| a.iter().collect())
            .unwrap_or_default();
        let several = paths.len() > 1 && paths.iter().all(|p| p.as_js_str().is_some());
        let running = if several {
            paths.iter().filter_map(|p| text_of(p)).collect()
        } else {
            vec![path]
        };
        return Some(Slow {
            waits: true,
            running,
        });
    }
    None
}

/// `toCheckpointLanes`: a checkpoint's lane by id, `fast` or `slow`; `None` for no object.
fn checkpoint_lanes(value: Option<&Value>) -> Option<Vec<(JsString, String)>> {
    let entries: Vec<(JsString, &Value)> = match value? {
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), v)).collect(),
        Value::Array(a) => a
            .iter()
            .enumerate()
            .map(|(i, v)| (JsString::from(i.to_string()), v))
            .collect(),
        _ => return None,
    };
    Some(
        entries
            .into_iter()
            .filter_map(|(id, lane)| match lane.as_str() {
                Some(l @ ("fast" | "slow")) => Some((id, l.to_owned())),
                _ => None,
            })
            .collect(),
    )
}

/// `readDaemonUsed(value, startedAt)`.
fn read_daemon_used(value: Option<&str>, started_at: f64) -> Option<LastUse> {
    let parsed = squeal_json::parse(value?).ok()?;
    let o = parsed.as_object()?;
    if o.get("v").and_then(number_of) != Some(1.0) {
        return None;
    }
    let epoch = |k: &str| {
        o.get(k)
            .and_then(number_of)
            .filter(|n| n.trunc() == *n && n.abs() <= 9_007_199_254_740_991.0 && *n >= 0.0)
    };
    let (used_at, active_at) = (epoch("usedAt")?, epoch("activeAt")?);
    (used_at >= started_at).then_some(LastUse { used_at, active_at })
}

struct Reader<'a> {
    db: &'a Connection,
    d: &'a FoundDaemon,
    table: &'a ProcessTable,
    namespace: Option<&'a str>,
    own_start: &'a dyn Fn(&FoundDaemon, f64) -> Option<bool>,
}

impl Reader<'_> {
    fn meta_text(&self, key: &str) -> Result<Option<String>, String> {
        let row = get(self.db, "SELECT value FROM meta WHERE key = ?", [key])?;
        Ok(match row.as_ref().and_then(|r| r.get("value")) {
            Some(rusqlite::types::Value::Text(t)) => Some(t.clone()),
            _ => None,
        })
    }

    /// `meta(row, what, decode, absent)`: `Ok(Some(absent))` without a row, `Ok(None)` (and
    /// named) in a format it does not know.
    fn meta<T>(
        &self,
        prefix: &str,
        what: &str,
        decode: impl Fn(Option<&Value>) -> Option<T>,
        absent: T,
        named: &mut Vec<PsUnknown>,
    ) -> Result<Option<T>, String> {
        let id = self.d.worktree_id.as_deref().unwrap_or("");
        let key = format!("{prefix}{id}");
        let Some(text) = self.meta_text(&key)? else {
            return Ok(Some(absent));
        };
        let parsed = squeal_json::parse(&text).ok();
        if let Some(value) = decode(parsed.as_ref()) {
            return Ok(Some(value));
        }
        self.name(named, what, format!("its {key} {UNKNOWN}"));
        Ok(None)
    }

    fn name(&self, named: &mut Vec<PsUnknown>, what: &str, why: String) {
        let pid = squeal_json::number(self.d.row.pid);
        named.push(PsUnknown::new(format!("daemon {pid} {what}"), why));
    }

    fn test_files(row: &Row) -> Result<Vec<Value>, String> {
        match json_parse(&row.text("test_files")?)? {
            Value::Array(files) => Ok(files),
            _ => Err("test_files is not a list".to_owned()),
        }
    }

    fn read(
        &self,
        runs: &mut Option<Vec<Row>>,
        named: &mut Vec<PsUnknown>,
    ) -> Result<DaemonWork, String> {
        let d = self.d;
        let id = d.worktree_id.clone().unwrap_or_default();
        let row = get(self.db, "SELECT * FROM worktrees WHERE id = ?", [&id])?;
        let started_at = match &row {
            None => None,
            Some(r) => r.num_or_null("daemon_started_at")?,
        };
        let version = match &row {
            None => None,
            Some(r) => r.text_or_null("daemon_version")?,
        };
        let theirs = started_at.is_some_and(|s| (self.own_start)(d, s) == Some(false));
        if theirs {
            self.name(
                named,
                "work",
                format!("its row is a predecessor's: its record, token and last use are {UNKNOWN} until it registers"),
            );
        }
        let token = match started_at {
            Some(s) if !theirs => self
                .meta(
                    "daemon-token:",
                    "token",
                    |v| {
                        let o = v?.as_object()?;
                        let token = o.get("token")?.as_str()?.to_owned();
                        let same = o.get("startedAt").and_then(number_of) == Some(s)
                            && match &version {
                                None => o.get("squealVersion").is_some_and(Value::is_null),
                                Some(v) => {
                                    o.get("squealVersion").and_then(Value::as_str)
                                        == Some(v.as_str())
                                }
                            };
                        Some(same.then_some(token))
                    },
                    None,
                    named,
                )?
                .flatten(),
            _ => None,
        };
        let record = match &row {
            Some(r) if !theirs => record_of(r, token.clone())?,
            _ => None,
        };
        let (mut pending, mut running) = (0.0, 0.0);
        for r in all(self.db, PENDING, [&id])? {
            let state = r.text("pending")?;
            let n = r.num("n")?;
            match state.as_str() {
                "queued" => pending = n,
                "running" => running = n,
                _ => {}
            }
        }
        let slow = self.meta(
            "slow-tier:",
            "slowWaiting",
            slow_of,
            Slow {
                waits: false,
                running: vec![],
            },
            named,
        )?;
        let mut lanes: Option<Option<Vec<(JsString, String)>>> = None;
        let mut lane_of =
            |checkpoint: &str, named: &mut Vec<PsUnknown>| -> Result<Option<String>, String> {
                if lanes.is_none() {
                    lanes = Some(self.meta(
                        "checkpoint-lanes.",
                        "checkpoint lanes",
                        checkpoint_lanes,
                        vec![],
                        named,
                    )?);
                }
                Ok(lanes
                    .as_ref()
                    .and_then(|l| l.as_ref())
                    .and_then(|l| l.iter().find(|(k, _)| *k == checkpoint))
                    .map(|(_, lane)| lane.clone()))
            };
        let since = if theirs {
            f64::INFINITY
        } else {
            started_at.unwrap_or(f64::INFINITY)
        };
        if runs.is_none() {
            let open = all(self.db, OPEN_RUNS, [])?;
            // `openRuns` keys them by `str(r, "worktree_id")`, which throws on another type.
            for r in &open {
                r.text("worktree_id")?;
            }
            *runs = Some(open);
        }
        let own_runs: Vec<&Row> = runs
            .as_ref()
            .into_iter()
            .flatten()
            .filter(|r| matches!(r.get("worktree_id"), Some(rusqlite::types::Value::Text(t)) if *t == id))
            .collect();
        let mut kept = Vec::new();
        for r in own_runs {
            if r.num("started_at")? >= since {
                kept.push(r);
            }
        }
        let mut tiers = Vec::new();
        for r in kept {
            let checkpoint_id = r.text_or_null("checkpoint_id")?;
            let files = Self::test_files(r)?;
            let slow_run = files.iter().any(|f| {
                let path = f
                    .as_object()
                    .and_then(|o| o.get("path"))
                    .and_then(Value::as_js_str);
                path.is_some_and(|p| {
                    slow.as_ref()
                        .is_some_and(|s| s.running.iter().any(|run| run == p))
                })
            });
            let lane = slow
                .as_ref()
                .map(|_| if slow_run { "slow" } else { "fast" });
            let run_id = r.text("id")?;
            let by_checkpoint = match &checkpoint_id {
                None => None,
                Some(c) => lane_of(c, named)?,
            };
            tiers.push(PsTier {
                run_id,
                lane: by_checkpoint.or(lane.map(str::to_owned)),
                files: files.len() as f64,
                started_at: r.num("started_at")?,
                checkpoint_id,
            });
        }
        let mut checkpoints = Vec::new();
        for r in all(self.db, OPEN_CHECKPOINTS, rusqlite::params![&id, since])? {
            let cid = r.text("id")?;
            let started = r.num("started_at")?;
            let lane = lane_of(&cid, named)?;
            checkpoints.push(PsCheckpoint {
                id: cid,
                started_at: started,
                lane,
                files: Self::test_files(&r)?.len() as f64,
            });
        }
        let slots = |v: Option<&Value>| v.and_then(Value::as_object).cloned();
        let harnesses = self.meta(
            "harness-process:",
            "consumer harnesses",
            slots,
            Default::default(),
            named,
        )?;
        let versions = self.meta(
            "consumer-version:",
            "consumer versions",
            slots,
            Default::default(),
            named,
        )?;
        let alive = alive_in(self.table, self.namespace);
        let mut consumers = Vec::new();
        for r in all(self.db, CONSUMERS, [&id])? {
            let session_id = r.text("session_id")?;
            let agent_id = r.text("agent_id")?;
            let of = format!("{session_id}\n{agent_id}");
            let harness = match harnesses.as_ref().and_then(|s| s.get(&of)) {
                None => None,
                Some(v) => {
                    let h = to_harness(v);
                    if h.is_none() {
                        self.name(
                            named,
                            &format!("consumer {session_id} harness"),
                            format!("its slot {UNKNOWN}"),
                        );
                    }
                    h
                }
            };
            let version = match versions.as_ref().and_then(|s| s.get(&of)) {
                None => None,
                Some(v) => {
                    let t = text_of(v);
                    if t.is_none() {
                        self.name(
                            named,
                            &format!("consumer {session_id} version"),
                            format!("its slot {UNKNOWN}"),
                        );
                    }
                    t
                }
            };
            consumers.push(ConsumerState {
                alive: alive(harness.as_ref()),
                session_id,
                agent_id,
                harness,
                version,
            });
        }
        let used_key = format!("daemon-used:{id}");
        let used_text = self.meta_text(&used_key)?;
        let last_use = match started_at {
            Some(s) if !theirs => read_daemon_used(used_text.as_deref(), s),
            _ => None,
        };
        if last_use.is_none() && record.is_some() {
            let why = match used_text {
                Some(_) => format!("its {used_key} is a predecessor's or {UNKNOWN} (D9)"),
                None => "its daemon records no last use: a release before D9 (D9)".to_owned(),
            };
            self.name(named, "lastUsedAt", why);
        }
        let root = match (&d.root, &row) {
            (Some(root), _) => Some(root.clone()),
            (None, Some(r)) => r.text_or_null("root")?,
            (None, None) => None,
        };
        if root.is_none() {
            self.name(
                named,
                "settings",
                "its root is unknown: the defaults stand in".to_owned(),
            );
        }
        let finite = |v: Option<&Value>| v.and_then(number_of).filter(|n| n.is_finite()).map(Some);
        let departed_at = self
            .meta("departed:", "departedAt", finite, None, named)?
            .flatten();
        Ok(DaemonWork {
            record,
            recorded_started_at: started_at,
            token,
            pending,
            running,
            tiers,
            checkpoints,
            consumers,
            departed_at,
            slow_waiting: slow.map(|s| s.waits),
            last_use,
            settings: settings_of(root.as_deref()),
        })
    }
}

/// `recordOf`: the row's daemon record; `None` when it names no socket.
fn record_of(row: &Row, token: Option<String>) -> Result<Option<DaemonRecord>, String> {
    let Some(socket_path) = row.text_or_null("daemon_socket")? else {
        return Ok(None);
    };
    Ok(Some(DaemonRecord {
        socket_path,
        started_at: row.num("daemon_started_at")?,
        heartbeat_at: row.num("daemon_heartbeat_at")?,
        heartbeat_interval_ms: row.num("daemon_heartbeat_interval_ms")?,
        squeal_version: row.text("daemon_version")?,
        token,
    }))
}
