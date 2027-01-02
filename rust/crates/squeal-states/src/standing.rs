//! Where each test file without a verdict stands (`standingsOf`, `src/core/status/standing.ts`),
//! from the rows the snapshot read: its class, and for one not current the one thing that holds
//! it, or what advances it.

use std::cell::OnceCell;
use std::collections::HashMap;

use squeal_json::{Object, Value};
use squeal_store::{Snapshot, StoreError};

use crate::claims::{Retried, claim_bound_ms, claimant_of, runner_part_bound_ms};
use crate::group_lane::lane_for;
use crate::input::{HostLoad, PolicyView};
use crate::model::{KeyRow, Kind, KnownState, RunRecord, TestFileRef, Validity};
use crate::published::{Quiet, published_batches, published_pool_waits, published_waits};
use crate::queue::QUEUE_UNKNOWN;
use crate::standing_facts::{Facts, unknown_standing};
use crate::states::{Tally, WorktreeStates, class_of};
use crate::unknown::{UnknownReasons, checks_by_file, keyed_unlisted};
use crate::yield_row::{YieldRow, live_yield_row};

/// What `standingsOf` reads beside the store: the rows the snapshot read, and the policy.
pub struct Reads<'a> {
    pub wt: &'a str,
    pub now: i64,
    pub policy: &'a dyn PolicyView,
    pub states: &'a WorktreeStates,
    pub keys: &'a [KeyRow],
    /// The header's JSON (`StatusHeader`).
    pub header: &'a Object,
    /// The live daemon's open runs and its start (`liveStartedAt`).
    pub runs: &'a [RunRecord],
    pub started_at: Option<i64>,
    /// The oldest row of a wait, for quiet or for the pool, that is the live daemon's.
    pub waits_since: Option<i64>,
    pub holds: &'a [Value],
    pub slow_slot: Option<&'a Value>,
    /// `readRetries(store)`.
    pub retries: &'a [Value],
    pub load: &'a dyn Fn() -> HostLoad,
    /// Whether a file with no pending phase is surely not queued.
    pub queue_known: bool,
    pub queue: &'a crate::Queue,
    pub revision: i64,
}

impl Reads<'_> {
    /// Whether a native daemon lives: it gives no start here, as stable's does.
    pub fn native(&self) -> bool {
        self.started_at.is_none() && self.waits_since.is_some()
    }
}

/// One worktree's standings, from one read (`standingsOf(...)`).
pub struct Standings<'a, 's, 'c> {
    pub(crate) s: &'s Snapshot<'c>,
    pub(crate) r: &'a Reads<'a>,
    pub(crate) rows: HashMap<String, &'a KeyRow>,
    pub(crate) notable: HashMap<String, Vec<&'a KnownState>>,
    /// Each promoted file's batch place (`publishedBatches`), by `testFileId`.
    pub(crate) promoted: HashMap<String, Option<Value>>,
    pub(crate) row: YieldRow,
    pub(crate) quiet: Option<Quiet>,
    pub(crate) pool: Option<HashMap<String, Value>>,
    /// `unlistedReason(header, policy)`.
    pub(crate) unlisted: Option<Object>,
    pub(crate) reasons: UnknownReasons<'s, 'c>,
    /// `setupsOf(states.notable)`: each project's global setup file.
    pub(crate) setups: HashMap<String, String>,
    pub(crate) retried: Retried<'a>,
    pub(crate) unbound: OnceCell<Option<String>>,
    pub(crate) not_current: OnceCell<i64>,
    /// Of each lane, a test file that runs now and how many others do (`running_now`).
    pub(crate) running: OnceCell<HashMap<String, (String, i64)>>,
}

impl<'a, 's, 'c> Standings<'a, 's, 'c> {
    pub fn new(s: &'s Snapshot<'c>, r: &'a Reads<'a>) -> Result<Self, StoreError> {
        let (wt, now) = (r.wt, r.now);
        let header = r.header;
        let promoted = (r.started_at)
            .map(|started| published_batches(s, wt, started, now))
            .transpose()?
            .unwrap_or_default();
        let (quiet, pool) = match r.waits_since {
            None => (None, None),
            Some(since) => (
                Some(published_waits(s, wt, since, now)?),
                Some(published_pool_waits(s, wt, since, now)?),
            ),
        };
        let refined = crate::header::refined_of(header);
        let revision = header.get("revision").and_then(Value::as_i64).unwrap_or(0);
        let lookup_only = r.policy.baseline_on_start() == "lookup-only";
        let reasons = UnknownReasons::new(
            s,
            wt,
            &r.states.notable,
            (refined, revision),
            (lookup_only, r.queue_known),
            now,
        )?;
        let setups = r
            .states
            .notable
            .iter()
            .filter(|st| st.check.kind == Kind::Setup)
            .map(|st| (st.check.project.clone(), st.check.test_path.clone()))
            .collect();
        Ok(Self {
            s,
            r,
            rows: r.keys.iter().map(|row| (row.test_file.id(), row)).collect(),
            notable: checks_by_file(&r.states.notable),
            promoted,
            row: live_yield_row(s, wt, r.started_at)?,
            quiet,
            pool,
            unlisted: unlisted_reason(header, r.policy),
            reasons,
            setups,
            retried: Retried::new(r.retries, wt),
            unbound: OnceCell::new(),
            not_current: OnceCell::new(),
            running: OnceCell::new(),
        })
    }

    /// `tally(ref)`: the file's own test and file checks counted.
    pub(crate) fn tally(&self, id: &str) -> Tally {
        self.r
            .states
            .file(id)
            .map(|f| f.checks.clone())
            .unwrap_or_default()
    }

    /// `facts.notCurrent()`: the worktree's test files not current.
    fn not_current(&self) -> i64 {
        *self.not_current.get_or_init(|| {
            let not = |row: &&KeyRow| {
                let own = self.tally(&row.test_file.id());
                class_of(Some(row), Some(&own)) != Validity::Current
            };
            self.r.keys.iter().filter(not).count() as i64
        })
    }

    pub(crate) fn lane_of(&self, file: &TestFileRef) -> String {
        lane_for(self.r.policy, file)
    }

    /// `{ kind: "claim", worktree, until: claimBound(policy, now) }`.
    pub(crate) fn claim(&self, root: String) -> Object {
        let mut o = Object::new();
        o.insert("kind", "claim");
        o.insert("worktree", root);
        let bound = claim_bound_ms(self.r.policy.runner_timeout_ms());
        o.insert("until", self.r.now as f64 + bound);
        o
    }

    /// `entryOf(ref, id, undefined).standing ?? .pending`; `None` for a current file, and for an
    /// unknown one with no key row.
    pub fn standing(&self, file: &TestFileRef) -> Result<Option<Object>, StoreError> {
        let id = file.id();
        let row = self.rows.get(&id).copied();
        let own = self.tally(&id);
        let state = class_of(row, Some(&own));
        if state == Validity::Current {
            return Ok(None);
        }
        let key = row.and_then(|r| r.key.as_deref());
        let claimant = match key.filter(|_| state != Validity::Pending) {
            None => None,
            Some(key) => claimant_of(self.s, self.r.wt, file, key, self.r.now)?,
        };
        let claim = claimant.map(|root| self.claim(root));
        let lookup_only = self.r.policy.baseline_on_start() == "lookup-only";
        if state == Validity::Stale {
            return Ok(Some(claim.unwrap_or_else(|| {
                let mut o = Object::new();
                if self.reasons.waits_for_setup(file) {
                    o.insert("kind", "setup-failed");
                    return o;
                }
                o.insert("kind", "stale");
                o.insert("verdict", word_of(&own).map_or(Value::Null, Value::from));
                o.insert("lookupOnly", lookup_only);
                o.insert("notCurrent", self.not_current());
                if !self.r.queue_known {
                    o.insert(QUEUE_UNKNOWN, true);
                }
                o
            })));
        }
        if state == Validity::Unknown {
            let Some(row) = row else {
                return Ok(None);
            };
            let notable = self.notable.get(&id).map_or(&[][..], Vec::as_slice);
            let unknown = self.reasons.of_counted(row, own.count, notable)?;
            let refined = crate::header::refined_of(self.r.header);
            let listing = self.unlisted.is_some() && keyed_unlisted(row, refined, own.count);
            if let Some(claim) = claim {
                return Ok(Some(claim));
            }
            if listing && let Some(unlisted) = &self.unlisted {
                return Ok(Some(unlisted.clone()));
            }
            let not_current = || self.not_current();
            let facts = Facts {
                lookup_only,
                install_command: self
                    .r
                    .header
                    .get("installCommand")
                    .cloned()
                    .unwrap_or(Value::Null),
                load: self.r.load,
                not_current: &not_current,
                queue_known: self.r.queue_known,
            };
            return Ok(Some(unknown_standing(&unknown, &facts)));
        }
        self.pending(file, &id, row, &own, key).map(Some)
    }
}

/// `unlistedReason(header, policy)`: while the runner part of the revision is pending, the
/// revision and the bound on each of its runner calls; `None` when it is listed.
fn unlisted_reason(header: &Object, policy: &dyn PolicyView) -> Option<Object> {
    let refined = header.get("refinedRevision").filter(|r| !r.is_null());
    if header.get("runnerPartPending") != Some(&Value::Bool(true)) || refined.is_none() {
        return None;
    }
    Some(unlisted(header, policy))
}

/// `unlisted(header, policy)`: the revision's own `unlisted` standing.
pub fn unlisted(header: &Object, policy: &dyn PolicyView) -> Object {
    let mut o = Object::new();
    o.insert("kind", "unlisted");
    o.insert(
        "revision",
        header.get("revision").cloned().unwrap_or(Value::Null),
    );
    o.insert(
        "callBoundMs",
        runner_part_bound_ms(policy.runner_timeout_ms()),
    );
    if let Some(runners) = header.get("listingRunners") {
        o.insert("runners", runners.clone());
    }
    o
}

/// `wordOf(checks)`: `fail` with a failing check, else `pass`, else `skip`.
fn word_of(checks: &Tally) -> Option<&'static str> {
    use crate::model::Outcome;
    [Outcome::Fail, Outcome::Pass, Outcome::Skip]
        .into_iter()
        .find(|o| checks.outcome[o.index()] > 0)
        .map(Outcome::as_str)
}
