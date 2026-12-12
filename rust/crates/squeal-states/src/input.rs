//! What the states sections take from other rows and from outside the store, as plain values
//! (spec 032 wave 2b, shared rules): the daemon view (row 032-12), the host load, the policy facts
//! ([`crate::PolicyFacts`], row 032-15), and the probes of processes and slot permits
//! (`squeal_presence::host::HostProbes`, row 032-16). `squeal-status` (row 032-08) fills them
//! from their real sources for `status --json`.

use std::rc::Rc;

use squeal_json::{JsString, Value};

use crate::model::{TestFileRef, number};
use crate::results::FingerprintRules;

/// The daemon as status reads it (`DaemonLiveness`, `statusView`), kept whole as JSON.
#[derive(Debug, Clone, PartialEq)]
pub struct DaemonView(pub Value);

impl DaemonView {
    pub fn alive(&self) -> bool {
        self.0["state"] == "alive"
    }

    /// `daemon.stopping`, when the view has one.
    pub fn stopping(&self) -> Option<&Value> {
        self.0.get("stopping").filter(|v| !v.is_null())
    }

    /// `daemon.since` of a down daemon; `None` when it is `null` or the daemon is alive.
    pub fn since(&self) -> Option<i64> {
        self.0.get("since").and_then(number)
    }

    /// Whether the live daemon's change feed is late (`daemon.late`).
    pub fn late(&self) -> bool {
        self.0.get("late").is_some_and(|v| !v.is_null())
    }
}

/// The host's load (`LoadNow`, `HostLoad`): the one-minute average, `None` where the platform has
/// none, and the CPUs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostLoad {
    pub one_minute: Option<f64>,
    pub cpus: i64,
}

/// A configured or default group as `groupView(policy).groups` resolves it (`ResolvedGroup`),
/// without its limits and description.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub name: String,
    /// `None` for a default group (`tests`, `slow`, `lint`).
    pub index: Option<i64>,
    /// `at`: `edit`, `commit`, `manual`, `idle`, ...
    pub at: String,
    pub after: Vec<String>,
    /// `quietMs`: any finite number of at least 0 (`atLeastZero`), as the JS number.
    pub quiet_ms: f64,
    /// `select.kind`: `tests` or `lint`.
    pub select: String,
    pub stop_requires: bool,
}

impl Group {
    /// `heldUntilAsked(group.at)`: a group that runs at a commit or on request only.
    pub fn held_until_asked(&self) -> bool {
        held_until_asked(&self.at)
    }
}

/// `heldUntilAsked`.
pub fn held_until_asked(at: &str) -> bool {
    at == "commit" || at == "manual"
}

/// `slowPolicyView` without `isSlow`: present when the policy declares slow files.
#[derive(Debug, Clone, PartialEq)]
pub struct SlowFacts {
    /// `slowGlobs`: the policy's globs, which may hold lone surrogates.
    pub slow_globs: Vec<JsString>,
    /// `stopWaitMs`: `stopWaitBoundMs` when Stop waits, any finite number of at least 0.
    pub stop_wait_ms: Option<f64>,
    /// `max(1, stop.maxHolds)`: a whole number (`Number.isInteger`), possibly past `i64`.
    pub max_holds: f64,
    pub pauses_only: bool,
}

/// What the states sections read of one worktree's policy.
pub trait PolicyView {
    /// `policy.checks.length > 0` (`groupTextsShown`).
    fn checks(&self) -> bool;
    /// `slowPolicyView(policy)` without `isSlow`; `None` without slow files.
    fn slow(&self) -> Option<&SlowFacts>;
    /// `groupView(policy).groups`, in order.
    fn groups(&self) -> &[Group];
    /// `groupView(policy).of(file).name`.
    fn group_of(&self, file: &TestFileRef) -> &str;
    /// `slowPolicyView(policy).isSlow(file)`; `false` without slow files.
    fn is_slow(&self, file: &TestFileRef) -> bool;
    /// `stopWaitBoundMs(policy)`.
    fn stop_wait_bound_ms(&self) -> f64;
    /// `policy.slow.maxParallel`: a whole number above 0 (`Number.isInteger`), possibly past `i64`.
    fn slow_max_parallel(&self) -> f64;
    /// The runners that list a revision's test files (`listingRunnersField`).
    fn listing_runners(&self) -> &[String];
    /// `policy.baseline.onStart`: `lookup-only` or `lookup-then-run-missing`.
    fn baseline_on_start(&self) -> &str;
    /// `policy.runner.timeoutMs`, a whole number above 0, possibly past `i64`; `None` with no
    /// run timeout.
    fn runner_timeout_ms(&self) -> Option<f64>;
    /// `policy.slow.trigger`: `continuous` or `idle`.
    fn slow_trigger(&self) -> &str;
    /// `kindOfProject(policy, project)`: `vitest`, `node-test`, `pytest` or `jest`.
    fn runner_kind(&self, project: &str) -> &str;
}

/// A recorded harness process (`HarnessProcess`), as a command hold names it.
#[derive(Debug, Clone, PartialEq)]
pub struct HarnessProcess {
    pub pid: i64,
    /// The rest of the record, as stored.
    pub record: Value,
}

/// A permit of a slot that is held, as `heldPermits` reads it (`HeldPermit`).
#[derive(Debug, Clone, PartialEq)]
pub struct HeldPermit {
    /// `{ kind: "holder", pid, worktreeId, since, ... }`, `{ kind: "missing" }` or
    /// `{ kind: "unreadable" }`.
    pub record: Value,
    /// The permit's lock could not be tried (`unknown: true`).
    pub unknown: bool,
}

/// What the states sections read outside the store: process liveness and slot permits.
pub trait Probes {
    /// `harnessGone(process, pidNamespace())`: the process is surely gone.
    fn harness_gone(&self, process: &HarnessProcess) -> bool;
    /// `pidRuns(pid)`: `kill(pid, 0)` succeeds or is refused.
    fn pid_runs(&self, pid: i64) -> bool;
    /// `heldPermits({ dir, permits, group })`; `None` when it throws.
    fn held_permits(&self, dir: &str, permits: f64, group: &str) -> Option<Vec<HeldPermit>>;
    /// The slow group's permits as `slowSlotOf` reads them (its directory from the user's
    /// `capacity.groupSlotScope` and `XDG_RUNTIME_DIR`); `None` when reading them throws.
    fn slow_slot_permits(&self, permits: f64) -> Option<Vec<HeldPermit>>;
}

/// Everything the states sections take besides the store.
pub struct Inputs<'a> {
    pub worktree_id: &'a str,
    /// The root the read was asked for; the worktree row's root wins when there is one.
    pub root: &'a str,
    pub now: i64,
    pub daemon: &'a DaemonView,
    /// The host load, read at most once and only when a section asks (`once(hostLoad)`).
    pub load: &'a dyn Fn() -> HostLoad,
    /// The policy at a worktree root; `None` when the root has none to read (no such root).
    pub policy: &'a dyn Fn(&str) -> Option<Rc<dyn PolicyView>>,
    pub probes: &'a dyn Probes,
    /// How stored fingerprints are compared and described (`sameFingerprint`, `fingerprintOf`).
    pub fingerprint: &'a FingerprintRules,
}
