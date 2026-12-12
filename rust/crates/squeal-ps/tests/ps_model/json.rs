//! The model's values as `test/contracts/ps-model/generate.ts` writes them: TypeScript's field
//! names, a `Map` as `{"$map": [[key, value], ...]}`, this run's uid as `"self"`.

use squeal_json::{Object, Value};
use squeal_ps::ProcessRow;
use squeal_ps::model::discover::{Discovery, FoundDaemon, SocketFile};
use squeal_ps::model::host::{PoolReading, PsHost};
use squeal_ps::model::measure::{CostSum, ProcessCost};
use squeal_ps::model::pids::PidMap;
use squeal_ps::model::store_processes::PsStoreProcess;
use squeal_ps::model::types::{Attribution, Mark, PsCheckpoint, PsTier, PsUnknown};
use squeal_ps::model::work::{ConsumerState, DaemonRecord, DaemonWork, WorkReading};

use crate::common::{num, obj, opt, row as row_with};

fn text(s: &str) -> Value {
    Value::from(s)
}

fn opt_text(s: Option<&String>) -> Value {
    s.map_or(Value::Null, |s| Value::from(s.as_str()))
}

fn opt_js(s: Option<&squeal_json::JsString>) -> Value {
    s.map_or(Value::Null, Value::from)
}

fn opt_bool(b: Option<bool>) -> Value {
    b.map_or(Value::Null, Value::Bool)
}

fn list<T>(items: &[T], f: impl Fn(&T) -> Value) -> Value {
    Value::Array(items.iter().map(f).collect())
}

fn pids(items: &[f64]) -> Value {
    list(items, |p| num(*p))
}

/// A `Map` keyed by pid.
pub fn map<T>(m: &PidMap<T>, f: impl Fn(&T) -> Value) -> Value {
    let entries = m
        .iter()
        .map(|(k, v)| Value::Array(vec![num(k), f(v)]))
        .collect();
    obj([("$map", Value::Array(entries))])
}

/// A row, `own_uid` written `"self"`.
pub fn row(r: &ProcessRow, own_uid: f64) -> Value {
    row_with(r, |uid| match uid {
        Some(u) if u == own_uid => text("self"),
        other => opt(other),
    })
}

pub fn unknown(u: &[PsUnknown]) -> Value {
    list(u, |u| obj([("what", text(&u.what)), ("why", text(&u.why))]))
}

pub fn store_process(s: &PsStoreProcess) -> Value {
    obj([
        ("pid", num(s.pid)),
        ("file", text(&s.file)),
        ("commonDir", opt_text(s.common_dir.as_ref())),
    ])
}

fn daemon(d: &FoundDaemon, own_uid: f64) -> Value {
    obj([
        ("row", row(&d.row, own_uid)),
        ("script", text(&d.script)),
        ("root", opt_text(d.root.as_ref())),
        ("lockWaitMs", num(d.lock_wait_ms)),
        ("harness", opt_text(d.harness.as_ref())),
        ("version", opt_text(d.version.as_ref())),
        ("plugins", opt_text(d.plugins.as_ref())),
        ("marketplace", opt_text(d.marketplace.as_ref())),
        ("worktreeId", opt_text(d.worktree_id.as_ref())),
        ("lockPath", opt_text(d.lock_path.as_ref())),
        ("commonDir", opt_text(d.common_dir.as_ref())),
        ("storePath", opt_text(d.store_path.as_ref())),
        ("holdsLock", opt_bool(d.holds_lock)),
    ])
}

fn socket(s: &SocketFile) -> Value {
    obj([
        ("path", text(&s.path)),
        ("worktreeId", text(&s.worktree_id)),
        ("mtimeMs", num(s.mtime_ms)),
        ("daemonPid", opt(s.daemon_pid)),
        ("listening", opt_bool(s.listening)),
    ])
}

pub fn discovery(d: &Discovery, own_uid: f64) -> Value {
    let mut o: Object = [("daemons", list(&d.daemons, |x| daemon(x, own_uid)))]
        .into_iter()
        .collect();
    if let Some(stores) = &d.store_processes {
        o.insert("storeProcesses", list(stores, store_process));
    }
    o.insert("sockets", list(&d.sockets, socket));
    o.insert("unknown", unknown(&d.unknown));
    Value::Object(o)
}

fn record(r: &DaemonRecord) -> Value {
    let mut o: Object = [
        ("socketPath", text(&r.socket_path)),
        ("startedAt", num(r.started_at)),
        ("heartbeatAt", num(r.heartbeat_at)),
        ("heartbeatIntervalMs", num(r.heartbeat_interval_ms)),
        ("squealVersion", text(&r.squeal_version)),
    ]
    .into_iter()
    .collect();
    if let Some(token) = &r.token {
        o.insert("token", Value::from(token));
    }
    Value::Object(o)
}

pub fn tier(t: &PsTier) -> Value {
    obj([
        ("runId", text(&t.run_id)),
        ("lane", opt_text(t.lane.as_ref())),
        ("files", num(t.files)),
        ("startedAt", num(t.started_at)),
        ("checkpointId", opt_text(t.checkpoint_id.as_ref())),
    ])
}

fn checkpoint(c: &PsCheckpoint) -> Value {
    obj([
        ("id", text(&c.id)),
        ("startedAt", num(c.started_at)),
        ("lane", opt_text(c.lane.as_ref())),
        ("files", num(c.files)),
    ])
}

fn consumer(c: &ConsumerState) -> Value {
    obj([
        ("sessionId", text(&c.session_id)),
        ("agentId", text(&c.agent_id)),
        (
            "harness",
            c.harness.as_ref().map_or(Value::Null, |h| {
                obj([
                    ("pid", num(h.pid)),
                    ("startTime", num(h.start_time)),
                    ("pidNamespace", Value::from(&h.pid_namespace)),
                ])
            }),
        ),
        ("alive", opt_bool(c.alive)),
        (
            "version",
            c.version.as_ref().map_or(Value::Null, Value::from),
        ),
    ])
}

fn work(w: &DaemonWork) -> Value {
    obj([
        ("record", w.record.as_ref().map_or(Value::Null, record)),
        ("recordedStartedAt", opt(w.recorded_started_at)),
        ("token", opt_js(w.token.as_ref())),
        ("pending", num(w.pending)),
        ("running", num(w.running)),
        ("tiers", list(&w.tiers, tier)),
        ("checkpoints", list(&w.checkpoints, checkpoint)),
        ("consumers", list(&w.consumers, consumer)),
        ("departedAt", opt(w.departed_at)),
        ("slowWaiting", opt_bool(w.slow_waiting)),
        (
            "lastUse",
            w.last_use.as_ref().map_or(Value::Null, |u| {
                obj([("usedAt", num(u.used_at)), ("activeAt", num(u.active_at))])
            }),
        ),
        (
            "settings",
            obj([
                ("idleExitMinutes", num(w.settings.idle_exit_minutes)),
                ("unusedExitMinutes", num(w.settings.unused_exit_minutes)),
                ("timeoutMs", num(w.settings.timeout_ms)),
            ]),
        ),
    ])
}

pub fn work_reading(w: &WorkReading) -> Value {
    obj([
        ("work", map(&w.work, work)),
        ("unknown", unknown(&w.unknown)),
    ])
}

pub fn attribution(a: &Attribution) -> Value {
    let processes = list(&a.processes, |p| {
        obj([
            ("pid", num(p.pid)),
            ("daemonPid", num(p.daemon_pid)),
            ("escaped", Value::Bool(p.escaped)),
            ("lane", opt_text(p.lane.as_ref())),
            ("runId", opt_text(p.run_id.as_ref())),
            ("runner", opt_text(p.runner.as_ref())),
            (
                "files",
                p.files
                    .as_ref()
                    .map_or(Value::Null, |f| list(f, |s| text(s))),
            ),
            ("descendants", pids(&p.descendants)),
        ])
    });
    let mut o: Object = [("processes", processes)].into_iter().collect();
    if let Some(hosts) = &a.hosts {
        let hosts = list(hosts, |h| {
            obj([
                ("pid", num(h.pid)),
                ("daemonPid", num(h.daemon_pid)),
                ("runner", opt_text(h.runner.as_ref())),
                ("target", opt_text(h.target.as_ref())),
            ])
        });
        o.insert("hosts", hosts);
    }
    let unowned = list(&a.unowned, |u| {
        obj([("pid", num(u.pid)), ("mark", text(&u.mark))])
    });
    o.insert("unowned", unowned);
    Value::Object(o)
}

pub fn pool(p: &PoolReading) -> Value {
    obj([
        (
            "pool",
            obj([
                ("slots", num(p.pool.slots)),
                ("held", opt(p.pool.held)),
                ("ceiling", num(p.pool.ceiling)),
            ]),
        ),
        ("permits", map(&p.permits, |n| num(*n))),
        (
            "foreign",
            list(&p.foreign, |f| {
                obj([("pid", num(f.pid)), ("path", text(&f.path))])
            }),
        ),
    ])
}

pub fn cost(c: &ProcessCost) -> Value {
    obj([
        ("cpuPct", opt(c.cpu_pct)),
        ("cpuMs", num(c.cpu_ms)),
        ("privateBytes", opt(c.private_bytes)),
        ("swapBytes", opt(c.swap_bytes)),
        ("reapedBy", opt(c.reaped_by)),
        ("reaperUnknown", Value::Bool(c.reaper_unknown)),
        ("left", Value::Bool(c.left)),
        ("childCpuUnread", Value::Bool(c.child_cpu_unread)),
    ])
}

pub fn sum(s: &CostSum) -> Value {
    obj([
        ("cpuPct", opt(s.cpu_pct)),
        ("cpuMs", num(s.cpu_ms)),
        ("privateBytes", opt(s.private_bytes)),
        ("swapBytes", opt(s.swap_bytes)),
        (
            "skipped",
            obj([
                ("cpuPct", num(s.skipped.cpu_pct)),
                ("privateBytes", num(s.skipped.private_bytes)),
                ("swapBytes", num(s.skipped.swap_bytes)),
            ]),
        ),
    ])
}

pub fn ps_host(h: &PsHost) -> Value {
    obj([
        (
            "load",
            h.load.map_or(Value::Null, |l| {
                Value::Array(l.into_iter().map(num).collect())
            }),
        ),
        ("cpus", num(h.cpus)),
        ("cpuPressure", opt(h.cpu_pressure)),
        (
            "memoryPressure",
            h.memory_pressure.map_or(Value::Null, |p| {
                obj([("some", num(p.some)), ("full", num(p.full))])
            }),
        ),
        ("memTotal", opt(h.mem_total)),
        ("memAvailable", opt(h.mem_available)),
        ("swapTotal", opt(h.swap_total)),
        ("swapUsed", opt(h.swap_used)),
        ("busyCpuPct", opt(h.busy_cpu_pct)),
    ])
}

pub fn mark(m: &Mark) -> Value {
    obj([
        ("token", text(&m.token)),
        ("lane", opt_text(m.lane.as_ref())),
        ("runId", opt_text(m.run_id.as_ref())),
    ])
}

pub fn pid_list(items: &[f64]) -> Value {
    pids(items)
}

fn locked_file(f: &squeal_ps::model::locks::PsLockedFile) -> Value {
    obj([
        ("path", text(&f.path)),
        ("exists", Value::Bool(f.exists)),
        (
            "holders",
            f.holders.as_ref().map_or(Value::Null, |h| {
                list(h, |h| {
                    obj([
                        ("pid", num(h.pid)),
                        ("command", Value::from(&h.command)),
                        ("waiting", Value::Bool(h.waiting)),
                    ])
                })
            }),
        ),
    ])
}

pub fn store_locks(l: &squeal_ps::model::locks::PsLocks) -> Value {
    obj([
        ("version", num(l.version)),
        (
            "repositories",
            list(&l.repositories, |r| {
                obj([
                    ("commonDir", text(&r.common_dir)),
                    ("current", Value::Bool(r.current)),
                    ("store", locked_file(&r.store)),
                    ("codeStore", locked_file(&r.code_store)),
                ])
            }),
        ),
    ])
}

fn held_model(h: &squeal_ps::model::held_commands::HeldCommandModel) -> Value {
    obj([
        ("root", opt_text(h.root.as_ref())),
        ("worktreeId", opt_js(h.worktree_id.as_ref())),
        ("commonDir", opt_text(h.common_dir.as_ref())),
        ("command", Value::from(&h.command)),
        ("placement", opt_text(h.placement.as_ref())),
        ("remoteMachineId", opt_js(h.remote_machine_id.as_ref())),
        ("wrapperPid", opt(h.wrapper_pid)),
        ("childPid", opt(h.child_pid)),
        ("until", opt(h.until)),
        ("permitIndex", opt(h.permit_index)),
        ("pids", pids(&h.pids)),
    ])
}

pub fn held_models(held: &[squeal_ps::model::held_commands::HeldCommandModel]) -> Value {
    list(held, held_model)
}

pub fn held_reading(r: &squeal_ps::model::held_commands::HeldReading) -> Value {
    obj([
        ("held", held_models(&r.held)),
        ("unknown", unknown(&r.unknown)),
    ])
}

pub fn held_shape(s: &squeal_ps::model::held_commands::PsHeldCommand) -> Value {
    obj([
        ("root", opt_text(s.root.as_ref())),
        ("worktreeId", opt_js(s.worktree_id.as_ref())),
        ("command", Value::from(&s.command)),
        ("placement", opt_text(s.placement.as_ref())),
        ("remoteMachineId", opt_js(s.remote_machine_id.as_ref())),
        ("pid", opt(s.pid)),
        ("wrapperPid", opt(s.wrapper_pid)),
        ("cpuPct", opt(s.cpu_pct)),
        ("privateBytes", opt(s.private_bytes)),
        ("swapBytes", opt(s.swap_bytes)),
        ("permitIndex", opt(s.permit_index)),
        ("until", opt(s.until)),
        ("remainingMs", opt(s.remaining_ms)),
    ])
}

pub fn pid_set(s: &squeal_ps::model::pids::PidSet) -> Value {
    obj([("$set", pids(&s.to_vec()))])
}
