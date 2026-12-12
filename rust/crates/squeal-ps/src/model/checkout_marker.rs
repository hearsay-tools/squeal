//! `checkout/marker.ts` (spec 023 D4.2, D6): a temporary checkout's `marker.json`, which names
//! its owner, commit and repository, and whether that owner lives (`ownerState`, over
//! `leaseProcessAlive` of `daemon/lease-process.ts`). The host reads `leaseProcessAlive` makes
//! (this process's PID namespace, `/proc/<pid>/stat`, signal 0) are injected ([`LeaseHost`]).

use std::fs;

use squeal_json::{JsString, Object, Value};

use crate::model::containers::{Signal, SignalRefusal, signal_zero};
use crate::model::path::join;

/// `MARKER_VERSION`.
pub const MARKER_VERSION: f64 = 1.0;

/// `LeaseProcess` (`types/daemon-writes.ts`): a process with its start time and PID namespace
/// where `/proc` gave them.
#[derive(Debug, Clone, PartialEq)]
pub struct LeaseProcess {
    pub pid: f64,
    pub start_time: Option<f64>,
    pub pid_namespace: Option<JsString>,
}

/// `CheckoutMarker`. The texts come from `JSON.parse`, so each may hold a lone surrogate.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckoutMarker {
    pub owner: LeaseProcess,
    /// The full commit id the tree is at.
    pub commit: JsString,
    /// The common dir of the repository the tree is a worktree of.
    pub common_dir: JsString,
    pub created_at: f64,
    /// The install's process group, by its leader.
    pub group: Option<LeaseProcess>,
    /// Present on a commit worktree only: the environment fingerprint it was made for.
    pub fingerprint: Option<JsString>,
    /// The commit daemon that claimed the worktree; it owns it from then on.
    pub daemon: Option<LeaseProcess>,
    /// The frozen install finished (`installed: true`; `false` where TypeScript leaves it out).
    pub installed: bool,
}

/// `OwnerState`: `live`, `dead` (its pid is free or reused), or `unknown` (another PID
/// namespace, unreadable).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerState {
    Live,
    Dead,
    Unknown,
}

impl OwnerState {
    /// The word TypeScript holds.
    pub fn text(self) -> &'static str {
        match self {
            OwnerState::Live => "live",
            OwnerState::Dead => "dead",
            OwnerState::Unknown => "unknown",
        }
    }
}

/// What `readProcStat` (`delivery/harness-process.ts`) gives that `harnessAlive` reads.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcStat {
    pub start_time: f64,
    /// The stat line's state field, `rest[0] ?? ""`.
    pub state: JsString,
}

/// The host `leaseProcessAlive` reads.
pub struct LeaseHost<'a> {
    /// `pidNamespace()`: this process's PID namespace (`readlink /proc/self/ns/pid`); `None`
    /// without `/proc`.
    pub namespace: Option<&'a str>,
    /// `readProcStat(pid)`: `Ok(None)` when its stat file is missing (`ENOENT`), `Err` when
    /// `readProcStat` throws (another read error, an unreadable line).
    pub stat: &'a dyn Fn(f64) -> Result<Option<ProcStat>, ()>,
    /// Signal 0, as `process.kill(pid, 0)` sends it ([`signal_zero`]).
    pub signal: Signal<'a>,
}

/// `leaseProcessAlive`: whether `holder` lives. `Some(false)` once it is surely gone (missing,
/// its PID reused, a zombie), `None` when that cannot be told (another PID namespace, an
/// unreadable stat). Without a start time and namespace, signal 0 tells whether its PID is in
/// use: `ESRCH` gone, `EPERM` alive, any other refusal unknown.
pub fn lease_process_alive(holder: &LeaseProcess, host: &LeaseHost<'_>) -> Option<bool> {
    if let (Some(start_time), Some(namespace)) = (holder.start_time, &holder.pid_namespace) {
        // `harnessAlive`: no namespace, or another, is unknown.
        let current = host.namespace?;
        if *namespace != current {
            return None;
        }
        return match (host.stat)(holder.pid) {
            Err(()) => None,
            Ok(stat) => Some(stat.is_some_and(|s| s.start_time == start_time && s.state != "Z")),
        };
    }
    match signal_zero(holder.pid, host.signal) {
        Ok(()) => Some(true),
        Err(SignalRefusal::NoProcess) => Some(false),
        Err(SignalRefusal::NotPermitted) => Some(true),
        Err(SignalRefusal::Other) => None,
    }
}

/// `markerPath`: the marker of the checkout folder `folder`.
pub fn marker_path(folder: &str) -> String {
    join(&[folder, "marker.json"])
}

/// `treePath`: the git worktree inside the checkout folder `folder`.
pub fn tree_path(folder: &str) -> String {
    join(&[folder, "tree"])
}

/// A JSON number's value, as `typeof value === "number"` admits it.
fn number_of(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

fn text_of(value: Option<&Value>) -> Option<JsString> {
    match value? {
        Value::String(text) => Some(text.clone()),
        _ => None,
    }
}

/// `leaseOf`, of a record whose `pid` is a number.
fn lease_of(record: &Object) -> Option<LeaseProcess> {
    Some(LeaseProcess {
        pid: number_of(record.get("pid"))?,
        start_time: number_of(record.get("startTime")),
        pid_namespace: text_of(record.get("pidNamespace")),
    })
}

/// `isRecord(value) && typeof value.pid === "number"`, as a lease.
fn lease_at(record: &Object, key: &str) -> Option<LeaseProcess> {
    lease_of(record.get(key)?.as_object()?)
}

/// `readMarker`: the marker of `folder`; `None` when it is missing, unreadable, not JSON or not
/// a marker. The file is decoded as `readFileSync(path, "utf8")` decodes it (U+FFFD for an
/// invalid sequence).
pub fn read_marker(folder: &str) -> Option<CheckoutMarker> {
    let bytes = fs::read(marker_path(folder)).ok()?;
    let value = squeal_json::parse(&String::from_utf8_lossy(&bytes)).ok()?;
    let record = value.as_object()?;
    if number_of(record.get("v")) != Some(MARKER_VERSION) {
        return None;
    }
    let owner = lease_at(record, "owner")?;
    Some(CheckoutMarker {
        owner,
        commit: text_of(record.get("commit"))?,
        common_dir: text_of(record.get("commonDir"))?,
        created_at: number_of(record.get("createdAt"))?,
        group: lease_at(record, "group"),
        fingerprint: text_of(record.get("fingerprint")),
        daemon: lease_at(record, "daemon"),
        installed: record.get("installed") == Some(&Value::Bool(true)),
    })
}

/// `ownerOf`: the process that owns the checkout now: a commit worktree's daemon once it claimed
/// it, else the creator.
pub fn owner_of(marker: &CheckoutMarker) -> &LeaseProcess {
    marker.daemon.as_ref().unwrap_or(&marker.owner)
}

/// `ownerState`.
pub fn owner_state(marker: &CheckoutMarker, host: &LeaseHost<'_>) -> OwnerState {
    match lease_process_alive(owner_of(marker), host) {
        None => OwnerState::Unknown,
        Some(true) => OwnerState::Live,
        Some(false) => OwnerState::Dead,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lease(start_time: Option<f64>, namespace: Option<&str>) -> LeaseProcess {
        LeaseProcess {
            pid: 7.0,
            start_time,
            pid_namespace: namespace.map(JsString::from),
        }
    }

    /// The `/proc` branch, which the golden cannot reach without the host's own namespace.
    #[test]
    fn a_lease_with_its_namespace_reads_the_stat() {
        let stat = |pid: f64| -> Result<Option<ProcStat>, ()> {
            match pid as i32 {
                7 => Ok(Some(ProcStat {
                    start_time: 50.0,
                    state: JsString::from("S"),
                })),
                _ => Ok(None),
            }
        };
        let never = |_: i32| -> Result<(), SignalRefusal> { panic!("no signal") };
        let host = LeaseHost {
            namespace: Some("pid:[9]"),
            stat: &stat,
            signal: &never,
        };
        let here = Some("pid:[9]");
        assert_eq!(
            lease_process_alive(&lease(Some(50.0), here), &host),
            Some(true)
        );
        assert_eq!(
            lease_process_alive(&lease(Some(51.0), here), &host),
            Some(false)
        );
        let other = Some("pid:[8]");
        assert_eq!(lease_process_alive(&lease(Some(50.0), other), &host), None);
        let gone = LeaseProcess {
            pid: 8.0,
            ..lease(Some(50.0), here)
        };
        assert_eq!(lease_process_alive(&gone, &host), Some(false));
        let zombie = |_: f64| -> Result<Option<ProcStat>, ()> {
            Ok(Some(ProcStat {
                start_time: 50.0,
                state: JsString::from("Z"),
            }))
        };
        let unreadable = |_: f64| -> Result<Option<ProcStat>, ()> { Err(()) };
        let lease = lease(Some(50.0), here);
        for (stat, want) in [
            (&zombie as &dyn Fn(f64) -> _, Some(false)),
            (&unreadable, None),
        ] {
            let host = LeaseHost { stat, ..host };
            assert_eq!(lease_process_alive(&lease, &host), want);
        }
        let without = LeaseHost {
            namespace: None,
            ..host
        };
        assert_eq!(lease_process_alive(&lease, &without), None);
    }
}
