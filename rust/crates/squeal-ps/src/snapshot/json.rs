//! `JSON.stringify` of the shapes `squeal ps --json` and `squeal ps --locks --json` print: each
//! object's keys in the order TypeScript's object literals and spreads put them.

use squeal_json::{JsString, Object, Value};

use crate::model::checkouts::{PsCheckout, PsFlag};
use crate::model::containers::PsContainer;
use crate::model::held_commands::PsHeldCommand;
use crate::model::host::{PsHost, PsPool};
use crate::model::lock_holders::LockHolder;
use crate::model::locks::{PsLockedFile, PsLocks};
use crate::model::measure::Skipped;
use crate::model::store_processes::PsStoreProcess;
use crate::model::types::PsUnknown;

use super::model::{PsFileFlag, PsOrphan, PsUnflaggedFiles};
use super::shape::PS_SHAPE_VERSION;
use super::shape::{Cost, PsSnapshot, PsSqueal};

pub(super) fn obj<const N: usize>(entries: [(&str, Value); N]) -> Value {
    let mut o = Object::new();
    for (k, v) in entries {
        o.insert(k, v);
    }
    Value::Object(o)
}

pub(super) fn list<T>(items: &[T], f: impl Fn(&T) -> Value) -> Value {
    Value::Array(items.iter().map(f).collect())
}

pub(super) fn text(s: &str) -> Value {
    Value::from(s)
}

pub(super) fn opt_text(s: Option<&String>) -> Value {
    s.map_or(Value::Null, |s| Value::from(s.as_str()))
}

pub(super) fn opt_js(s: Option<&JsString>) -> Value {
    s.map_or(Value::Null, Value::from)
}

pub(super) fn insert_cost(o: &mut Object, cost: &Cost) {
    o.insert("cpuPct", cost.cpu_pct);
    o.insert("cpuMs", cost.cpu_ms);
    o.insert("privateBytes", cost.private_bytes);
    o.insert("swapBytes", cost.swap_bytes);
}

pub(super) fn skipped(s: &Skipped) -> Value {
    obj([
        ("cpuPct", s.cpu_pct.into()),
        ("privateBytes", s.private_bytes.into()),
        ("swapBytes", s.swap_bytes.into()),
    ])
}

/// `PsFlag`: also a checkout's.
pub fn flag(f: &PsFlag) -> Value {
    obj([
        ("flag", text(f.flag)),
        ("reason", Value::from(&f.reason)),
        ("command", opt_js(f.command.as_ref())),
    ])
}

pub(super) fn flags(f: &[PsFlag]) -> Value {
    list(f, flag)
}

pub(super) fn unknown(u: &PsUnknown) -> Value {
    obj([("what", text(&u.what)), ("why", text(&u.why))])
}

fn host(h: &PsHost) -> Value {
    obj([
        (
            "load",
            h.load.map_or(Value::Null, |l| Value::from(l.to_vec())),
        ),
        ("cpus", h.cpus.into()),
        ("cpuPressure", h.cpu_pressure.into()),
        (
            "memoryPressure",
            h.memory_pressure.map_or(Value::Null, |p| {
                obj([("some", p.some.into()), ("full", p.full.into())])
            }),
        ),
        ("memTotal", h.mem_total.into()),
        ("memAvailable", h.mem_available.into()),
        ("swapTotal", h.swap_total.into()),
        ("swapUsed", h.swap_used.into()),
        ("busyCpuPct", h.busy_cpu_pct.into()),
    ])
}

fn pool(p: &PsPool) -> Value {
    obj([
        ("slots", p.slots.into()),
        ("held", p.held.into()),
        ("ceiling", p.ceiling.into()),
    ])
}

fn squeal(s: &PsSqueal) -> Value {
    obj([
        ("daemons", s.daemons.into()),
        ("testProcesses", s.test_processes.into()),
        ("cpuPct", s.cpu_pct.into()),
        ("cpuShare", s.cpu_share.into()),
        ("privateBytes", s.private_bytes.into()),
        ("memoryShare", s.memory_share.into()),
        ("swapBytes", s.swap_bytes.into()),
        ("skipped", skipped(&s.skipped)),
        ("pool", pool(&s.pool)),
    ])
}

fn held_command(h: &PsHeldCommand) -> Value {
    obj([
        ("root", opt_text(h.root.as_ref())),
        ("worktreeId", opt_js(h.worktree_id.as_ref())),
        ("command", Value::from(&h.command)),
        ("placement", opt_text(h.placement.as_ref())),
        ("remoteMachineId", opt_js(h.remote_machine_id.as_ref())),
        ("pid", h.pid.into()),
        ("wrapperPid", h.wrapper_pid.into()),
        ("cpuPct", h.cpu_pct.into()),
        ("privateBytes", h.private_bytes.into()),
        ("swapBytes", h.swap_bytes.into()),
        ("permitIndex", h.permit_index.into()),
        ("until", h.until.into()),
        ("remainingMs", h.remaining_ms.into()),
    ])
}

fn orphan(p: &PsOrphan) -> Value {
    obj([
        ("pid", p.pid.into()),
        ("comm", Value::from(&p.comm)),
        ("startedAt", p.started_at.into()),
        ("flags", flags(&p.flags)),
    ])
}

fn file(f: &PsFileFlag) -> Value {
    obj([
        ("flag", text(f.flag)),
        ("reason", text(&f.reason)),
        ("path", text(&f.path)),
        ("count", f.count.into()),
        ("bytes", f.bytes.into()),
        ("command", Value::from(&f.command)),
    ])
}

fn unflagged(u: &PsUnflaggedFiles) -> Value {
    obj([("kind", text(u.kind)), ("count", u.count.into())])
}

/// `PsCheckout`: `kind` and `daemon` only for a commit worktree.
pub fn checkout(c: &PsCheckout) -> Value {
    let mut o = Object::new();
    o.insert("path", c.path.as_str());
    o.insert("folder", c.folder.as_str());
    o.insert("commit", opt_js(c.commit.as_ref()));
    o.insert("commonDir", opt_js(c.common_dir.as_ref()));
    o.insert("pid", c.pid);
    o.insert("createdAt", c.created_at);
    if let Some(daemon) = c.commit_daemon {
        o.insert("kind", "commit");
        o.insert("daemon", daemon);
    }
    o.insert("owner", c.owner.text());
    o.insert("flags", flags(&c.flags));
    Value::Object(o)
}

fn store_process(s: &PsStoreProcess) -> Value {
    obj([
        ("pid", s.pid.into()),
        ("file", text(&s.file)),
        ("commonDir", opt_text(s.common_dir.as_ref())),
    ])
}

fn container(c: &PsContainer) -> Value {
    obj([
        ("id", Value::from(&c.id)),
        ("name", text(&c.name)),
        ("state", text(&c.state)),
        ("worktree", text(&c.worktree)),
        ("target", text(&c.target)),
        ("image", text(&c.image)),
        ("pid", c.pid.into()),
        ("ownerAlive", c.owner_alive.into()),
    ])
}

/// `JSON.stringify(snapshot)`.
pub fn snapshot_json(s: &PsSnapshot) -> String {
    let mut o = Object::new();
    o.insert("v", PS_SHAPE_VERSION);
    o.insert("at", s.at);
    o.insert("sampleMs", s.sample_ms);
    o.insert("platform", s.platform);
    o.insert("memory", s.memory);
    o.insert("host", host(&s.host));
    o.insert("squeal", squeal(&s.squeal));
    o.insert(
        "repositories",
        list(&s.repositories, super::json_daemon::repository),
    );
    o.insert("heldCommands", list(&s.held_commands, held_command));
    o.insert("orphans", list(&s.orphans, orphan));
    o.insert("files", list(&s.files, file));
    let unflagged_files = s
        .unflagged_files
        .as_ref()
        .map_or(Value::Null, |u| list(u, unflagged));
    o.insert("unflaggedFiles", unflagged_files);
    o.insert("flags", s.flags);
    o.insert("unknown", list(&s.unknown, unknown));
    o.insert("checkouts", list(&s.checkouts, checkout));
    o.insert("storeProcesses", list(&s.store_processes, store_process));
    if let Some(containers) = &s.containers {
        o.insert("containers", list(containers, container));
    }
    squeal_json::to_string(&Value::Object(o))
}

fn holder(h: &LockHolder) -> Value {
    obj([
        ("pid", h.pid.into()),
        ("command", Value::from(&h.command)),
        ("waiting", h.waiting.into()),
    ])
}

fn locked_file(f: &PsLockedFile) -> Value {
    obj([
        ("path", text(&f.path)),
        ("exists", f.exists.into()),
        (
            "holders",
            f.holders.as_ref().map_or(Value::Null, |h| list(h, holder)),
        ),
    ])
}

/// `JSON.stringify(locks)` of `squeal ps --locks --json`.
pub fn locks_json(l: &PsLocks) -> String {
    let repositories = list(&l.repositories, |r| {
        obj([
            ("commonDir", text(&r.common_dir)),
            ("current", r.current.into()),
            ("store", locked_file(&r.store)),
            ("codeStore", locked_file(&r.code_store)),
        ])
    });
    squeal_json::to_string(&obj([
        ("version", l.version.into()),
        ("repositories", repositories),
    ]))
}
