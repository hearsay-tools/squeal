//! Decision inputs for native Stop on private scratch stores.
mod files;
mod guard;
mod policy;
mod recorded;
mod side;
pub(crate) mod tree;

pub use guard::{EditProof, Guard, code_seen_up_to, edit_proof};
pub use policy::Policy;
pub use recorded::{Counts, Recorded, RecordedFailure};
pub use side::{LintFile, SideFacts};
pub use test_news::RecordedClass;
pub use tree::clean_head;

use crate::{
    consumers::{Pin, Slot},
    context::{self, External, Status},
    hook_read::Moved,
    registration::evidence::Evidence,
    settlement, test_news,
};
use rusqlite::{Error, Result, Transaction};
use squeal_hooks::{Harness, news, stop};
use squeal_json::{JsString as J, Value};
use squeal_store::repos::Registration;
use squeal_text::daemon::{Daemon, StartMark};

/// Inputs from one pinned main snapshot. Never pair an inspection with a fresh proof.
pub struct Inputs<'a> {
    pub pin: &'a Pin,
    pub turn: u64,
    pub harness: Harness,
    pub endpoint: bool,
    pub external: &'a External,
    pub status: &'a Status,
    pub tests: &'a test_news::Read,
    pub roots: &'a news::TempRoots,
    pub engine: Option<&'a Evidence>,
}

/// Owned except for group names and policy. Probe and recheck sides outside SQL;
/// the caller sets `fast.news` only for a report it actually admitted.
pub struct Facts<'a> {
    policy: &'a Policy,
    pub guard: Guard,
    pub fast: stop::FastRead,
    pub sides: SideFacts<'a>,
    pub idle: Option<stop::Idle>,
    pub fresh: bool,
    /// When present, FastRead's failure and checkpoint flags are recorded
    /// policy inputs only. Use these subjects, not the live speech path.
    pub recorded: Option<Recorded>,
    turn: u64,
    holds: u64,
    revision: u64,
    daemon: stop::Daemon,
    endpoint: bool,
    runner_untold: bool,
    files: files::Files<'a>,
    tests: Vec<&'a str>,
    lint: Vec<&'a str>,
}

fn unsigned(n: i64) -> Result<u64> {
    n.try_into().map_err(|_| Error::InvalidQuery)
}
fn daemon(s: &Status, recorded: bool) -> Result<stop::Daemon> {
    let raw;
    let view = if recorded {
        // Header presentation applies this consumer's told-start grace. Policy
        // needs the original presence decision, including stopped-by-request.
        raw = Daemon::decode(&s.raw["daemon"], "daemon").map_err(|_| Error::InvalidQuery)?;
        &raw
    } else {
        s.header.daemon.as_ref().ok_or(Error::InvalidQuery)?
    };
    Ok(match view {
        Daemon::Alive(_) => stop::Daemon::Up,
        Daemon::Down(d) if d.stopped => stop::Daemon::StoppedByRequest,
        Daemon::Down(d) if d.start_mark == Some(StartMark::Start) && !d.start_stopped => {
            stop::Daemon::Starting
        }
        Daemon::Down(_) => stop::Daemon::Down,
    })
}

/// Project the paired status and test reads before releasing their main snapshot.
/// History is not evidence that a required test completed or a failure is current.
pub fn read<'a>(tx: &Transaction<'_>, policy: &'a Policy, i: Inputs<'_>) -> Result<Facts<'a>> {
    project(tx, policy, i, None)
}

pub(crate) fn recorded<'a>(
    tx: &Transaction<'_>,
    policy: &'a Policy,
    i: Inputs<'_>,
) -> Result<Facts<'a>> {
    if i.engine.is_some() {
        return Err(Error::InvalidQuery);
    }
    let stored = i.tests.recorded_stop()?;
    project(tx, policy, i, Some(&stored))
}

fn project<'a>(
    tx: &Transaction<'_>,
    policy: &'a Policy,
    i: Inputs<'_>,
    stored: Option<&[RecordedClass]>,
) -> Result<Facts<'a>> {
    let status = i.status;
    let snap = i.tests.snapshot(i.roots);
    if i.external.worktree() != policy.worktree
        || i.pin.key().identity().worktree_id != policy.worktree
        || policy.loaded != i.external.policy().policy
        || status.revision != snap.revision
        || snap.fresh != i.engine.is_some_and(|e| e.fresh)
    {
        return Err(Error::InvalidQuery);
    }
    // An edit recorded between the engine's answer and this read (032-917).
    if i.engine.is_some_and(|e| e.revision != snap.revision) {
        return Err(Moved::sql("the store has another revision"));
    }
    if let Some(e) = i.engine
        && (*e.policy() != policy.loaded
            || (e.fresh
                && (!e.ready
                    || e.quiet
                    || e.refining
                    || e.omitted.is_none()
                    || e.growth != Some(crate::inventory::stamp(tx)?))))
    {
        return Err(Error::InvalidQuery);
    }
    let guard = Guard::capture(tx, &i, stored.is_some())?;
    let turn = i.pin.turn(tx)?;
    let idle = turn
        .idle
        .as_ref()
        .map(settlement::idle)
        .transpose()
        .map_err(|_| Error::InvalidQuery)?;
    let mut recorded = stored.map(|_| Recorded::default());
    let files = files::read(policy, &i, &snap, stored.zip(recorded.as_mut()))?;
    let stop = policy.loaded.get("stop").ok_or(Error::InvalidQuery)?;
    let raw = &status.raw;
    let (fast_pending, lane_pending) = stored_pending(raw)?;
    let fast = stop::FastRead {
        recorded: i.pin.read(tx, Slot::StopWait)?.waits(i.harness),
        fast_pending: fast_pending || files.refining || (stored.is_none() && files.fast_pending),
        lane_pending: (stored.is_none() && files.lane_pending) || lane_pending,
        worktree_held: status.header.worktree_held()
            || i.engine
                .is_some_and(|e| e.hold_until.is_some() || e.conflict),
        current_failure: files.current_failure,
        block_known: stop["blockOnKnownFailures"]
            .as_bool()
            .ok_or(Error::InvalidQuery)?,
        require_full: stop["requireFullSuite"]
            .as_bool()
            .ok_or(Error::InvalidQuery)?,
        full_at_revision: (snap.fresh || stored.is_some())
            && raw["fullSuite"]["atCurrentRevision"]
                .as_bool()
                .ok_or(Error::InvalidQuery)?,
        complexity_blocking: policy.code.is_some(),
        registration_failures: !status.known.is_empty(),
        ..Default::default()
    };
    let tests = policy.required_tests()?;
    Ok(Facts {
        policy,
        guard,
        fast,
        sides: SideFacts::default(),
        idle,
        files,
        tests,
        lint: policy.lint_groups.iter().map(String::as_str).collect(),
        fresh: snap.fresh,
        recorded,
        turn: i.turn,
        holds: unsigned(turn.holds)?,
        revision: unsigned(status.revision)?,
        daemon: daemon(status, stored.is_some())?,
        endpoint: i.endpoint,
        runner_untold: context::runner_untold(tx, i.pin, raw)?,
    })
}

/// As in isFastPending: subtract all group lanes, not just required ones.
/// Runner refinement is a separate input to both Stop paths.
pub(crate) fn stored_pending(raw: &Value) -> Result<(bool, bool)> {
    let lanes = raw.get("lanePending").or_else(|| raw.get("slowPending"));
    let count = |v: &Value| v.as_i64().ok_or(Error::InvalidQuery);
    let fast_pending = count(&raw["counts"]["pending"])?
        + count(&raw["testFilesWithoutChecks"]["pending"])?
        > match lanes {
            Some(l) => count(&l["checks"])? + count(&l["testFilesWithoutChecks"])?,
            None => 0,
        };
    let lane_pending = lanes.is_some_and(|l| l["testFiles"].as_i64().is_some_and(|n| n > 0));
    Ok((fast_pending, lane_pending))
}

impl Facts<'_> {
    pub fn code_bound(&self) -> Option<&Registration> {
        self.guard.bound.as_ref()
    }
    pub fn view<'a>(&'a self, clean_head: Option<&'a str>) -> stop::View<'a> {
        stop::View {
            turn: self.turn,
            holds: self.holds,
            idle: self.idle.is_some(),
            handoff_ms: self.idle.as_ref().and_then(|i| i.handoff_ms),
            revision: self.revision,
            daemon: self.daemon,
            endpoint: self.endpoint,
            runner_untold: self.runner_untold,
            edits: self.guard.edits.edits(clean_head),
        }
    }
    pub fn required(&self) -> stop::Required<'_> {
        stop::Required {
            tests: &self.tests,
            lint: &self.lint,
            refining: self.files.refining,
            open_tests: &self.files.open,
            untold_tests: &self.files.untold,
            open_lint: &self.sides.open_groups,
            untold_lint: &self.sides.untold_groups,
            blocking_lint: self.sides.required_reason.is_some(),
            max_holds: self.policy.max_holds,
            group_texts: self.policy.groups.checks(),
        }
    }
    pub fn end_turn(&self, pending_only: bool, handoff_ms: Option<u64>) -> stop::Idle {
        stop::end_turn(
            &self.files(),
            self.revision,
            self.files.refining,
            pending_only,
            handoff_ms,
        )
    }
    pub fn files(&self) -> stop::Files<'_> {
        self.files.borrow()
    }
    /// In unrestricted `news::plan` order, for IdleWait's index selection.
    pub fn entries(&self) -> Vec<stop::Delta<'_>> {
        self.files.entries()
    }
    /// Whether a policy can keep the turn going, whatever the results are.
    pub fn may_hold(&self) -> bool {
        self.required().enabled()
            || self.policy.lint_blocking
            || self.fast.block_known
            || self.fast.require_full
            || self.fast.complexity_blocking
            || self.fast.worktree_held
    }
    /// Whether a failure is recorded that the session has not heard, current or
    /// not.
    pub fn undelivered_failure(&self) -> bool {
        self.files.undelivered_failure
    }
    /// Indices into this read's news::Snapshot.states, preserving store order.
    pub fn untold_indices(&self) -> &[usize] {
        &self.files.indices
    }
    /// Project NUL path, in the same order as `required().open_tests`.
    pub fn open_files(&self) -> &[J] {
        &self.files.open_files
    }
    /// Running and predecessor counts for `stop::Hold::pending_before`.
    pub fn pending_before(&self, group: &str) -> (bool, Vec<(&str, u64)>) {
        self.files.pending_before(self.policy, group)
    }
}
