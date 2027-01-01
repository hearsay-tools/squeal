//! Scratch result persistence, 032-64. The caller owns commit and acknowledgement.
pub(crate) mod again;
pub(crate) mod dormant;
mod history;
mod imported;
mod inventory;
mod legacy;
mod metadata;
pub(crate) mod remote;
mod stored;
pub(crate) mod times;
pub(crate) mod unresolved;
#[cfg(feature = "daemon-allocator")]
pub(crate) mod upgrade;
#[cfg(feature = "daemon-allocator")]
pub use upgrade::pending_upgrade;
mod write;

pub use history::load;
pub(crate) use history::{load_selected, load_with};
pub(crate) use imported::{Mark, lost, mark};
#[cfg(feature = "dev-harness")]
pub use inventory::classified;
pub(crate) use inventory::{
    Files, Invalidation, invalidate, invalidate_files, reclassify_beside, reclassify_files,
    reclassify_partial,
};
pub use inventory::{reclassify, settle};
pub use legacy::legacy_copied;
pub(crate) use legacy::{copy_legacy, owe_legacy};
use rusqlite::{Result, Transaction, params};
use squeal_engine::{
    assembly::{Asked, PendingRun, Unresolved, WorktreeEngine, Write},
    outcomes::{Check, Decision, End, Failure, Outcome, Provenance, State, Transition},
};
use squeal_json::{Value, object, to_string};
use squeal_store::repos::TestFileRef;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    io,
};

/// No ledger ids or scheduler tokens leave the engine. Empty decisions are
/// still in the ordered selection in runs.test_files, which also records what
/// sets the run stored.
#[derive(Clone, Debug)]
pub struct Captured {
    run: Provenance,
    pub(crate) checkpoint_id: Option<String>,
    revision: i64,
    at: i64,
    started_at: i64,
    tier_load: Option<f64>,
    pub(crate) log_dir: String,
    end: End,
    selection: String,
    changes: Vec<Change>,
    setups: squeal_engine::outcomes::Setups,
    /// One for each change. None in a batch made without an engine, whose new
    /// failures nobody looks at again.
    asked: Vec<Asked>,
    not_run: Option<Value>,
    unresolved: Vec<Unresolved>,
    /// Files that get their key with the result, and the revision of the rows.
    keys: (i64, Vec<TestFileRef>),
}

impl Captured {
    /// What `capture` reads from the engine, for a batch made without one.
    #[must_use]
    pub fn leaving(mut self, unresolved: Vec<Unresolved>) -> Self {
        self.unresolved = unresolved;
        self
    }

    pub(crate) fn touched(&self) -> Vec<TestFileRef> {
        self.changes.iter().map(|c| c.file.clone()).collect()
    }

    /// Only after restoring pending file claims. A setup is not a test
    /// result, even if its path also names a test. Repeated failures refresh
    /// the observation revision. Only recoveries are absent from `failed`.
    pub(crate) fn touched_setups<'a>(
        &'a self,
        notes: &'a [Notification],
    ) -> impl Iterator<Item = TestFileRef> + 'a {
        let recovered = notes
            .iter()
            .filter(|n| n.transition.check == Check::Setup && n.transition.to == Outcome::Pass);
        self.setups
            .failed
            .iter()
            .map(|(f, _)| f.clone())
            .chain(recovered.map(|n| n.file.clone()))
    }
}

#[derive(Clone, Debug)]
struct Change {
    file: TestFileRef,
    key: Option<String>,
    /// As in `FileOutcome`.
    seen_at: Option<String>,
    other: Option<(String, Vec<State>)>,
    remote: Option<String>,
    states: Vec<State>,
    failures: HashMap<Check, Failure>,
    transitions: Vec<Transition>,
}

/// Publish only after a definite commit. Revision is the transition's, not the selection's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub id: i64,
    pub worktree: String,
    pub revision: i64,
    pub at: i64,
    pub file: TestFileRef,
    pub transition: Transition,
}

pub fn capture(engine: &WorktreeEngine) -> io::Result<Captured> {
    if let Some((_, Write::Results(_))) = engine.pending()
        && let Some(run) = engine.pending_run()
    {
        let mut captured = Captured::try_from(run)?;
        captured.tier_load = engine.pending_tier_load();
        captured.not_run = engine.pending_not_run().cloned();
        captured.unresolved = engine.pending_unresolved();
        // A file without a change has no result, so it has no entry either.
        let run = engine
            .pending_run()
            .into_iter()
            .flat_map(|r| &r.batch.files);
        captured.asked = run
            .zip(engine.pending_asks())
            .filter(|(f, _)| f.decision == Decision::Accepted || !f.states.is_empty())
            .map(|(_, asked)| asked)
            .collect();
        captured.keys = engine.pending_keys();
        return Ok(captured);
    }
    Err(io::Error::other("no pending result run"))
}

impl TryFrom<PendingRun<'_>> for Captured {
    type Error = io::Error;
    fn try_from(pending: PendingRun<'_>) -> io::Result<Self> {
        let b = pending.batch;
        let mut changes = vec![];
        let mut selection = vec![];
        for f in &b.files {
            let accepted = f.decision == Decision::Accepted;
            let own = accepted.then_some((f.key.as_str(), &f.states[..]));
            let other = f.other.as_ref().map(|(k, s)| (k.as_str(), &s[..]));
            if f.states
                .iter()
                .chain(other.into_iter().flat_map(|(_, s)| s))
                .any(|s| s.check == Check::Setup)
            {
                return Err(io::Error::other("setup in file results"));
            }
            selection.push(stored::recorded(
                &f.file,
                own.into_iter().chain(other),
                f.ignored_computed,
            ));
            // A file that keeps no result has none here either: no key.
            // Of a run in doubt only the failures are known (032-1318).
            let unknown = |s: &State| s.outcome == Outcome::Unknown;
            let seen = accepted || f.decision == Decision::Seen;
            if !seen && f.states.is_empty() {
                continue;
            }
            if !f.states.iter().any(|s| s.check == Check::File)
                || (accepted && f.key.is_empty())
                || (accepted && f.states.iter().any(unknown))
                || f.states.iter().all(unknown) == seen
            {
                return Err(io::Error::other(format!(
                    "invalid state set for {:?} in {}",
                    f.file, b.run.run_id
                )));
            }
            changes.push(Change {
                file: f.file.clone(),
                key: accepted.then(|| f.key.clone()),
                seen_at: f.seen_at.clone(),
                other: f.other.clone(),
                remote: f.remote.clone(),
                states: f.states.clone(),
                failures: f.failures.clone(),
                transitions: f.transitions.clone(),
            });
        }
        Ok(Self {
            run: b.run.clone(),
            checkpoint_id: None,
            revision: b.revision,
            at: b.at,
            started_at: pending.started_at,
            tier_load: None,
            log_dir: pending
                .log_dir
                .to_str()
                .ok_or_else(|| io::Error::other("non-UTF-8 run log directory"))?
                .into(),
            end: b.end,
            selection: to_string(&Value::Array(selection)),
            changes,
            setups: b.setups.clone(),
            asked: vec![],
            not_run: None,
            unresolved: vec![],
            keys: (0, vec![]),
        })
    }
}

/// Apply once, or retry unchanged only on a proven rollback. A conflicting
/// run id fails even when the new run happens to select identical inputs.
pub fn apply(tx: &Transaction<'_>, batch: &Captured) -> Result<Vec<Notification>> {
    Ok(apply_with_looks(tx, batch)?.0)
}

/// With the files whose new failure is to be looked at again, at their keys.
type Looks = Vec<(TestFileRef, String)>;
pub(crate) fn apply_with_looks(
    tx: &Transaction<'_>,
    batch: &Captured,
) -> Result<(Vec<Notification>, Looks)> {
    let run = &batch.run;
    let end = match batch.end {
        End::Completed | End::Cancelled => "completed",
        End::TimedOut => "timed-out",
        End::Crashed | End::Invalid | End::Lost | End::NotStarted => "crashed",
    };
    tx.execute(
        "INSERT INTO runs (id,worktree_id,revision,test_files,checkpoint_id,log_dir,started_at,ended_at,end_state)
         VALUES (?,?,?,?,?,?,?,?,?)",
        params![run.run_id, run.worktree, run.revision, batch.selection, batch.checkpoint_id, batch.log_dir,
            batch.started_at, batch.at, end],
    )?;
    let mut notes = vec![];
    let mut writer = write::Writer::new(tx)?;
    metadata::flips(tx, batch)?;
    let due = again::due(tx, batch)?;
    let mut failures = metadata::Failures::read(tx, &run.worktree)?;
    let mut keyed = tx.prepare(
        "UPDATE main.test_file_keys SET key=?5 WHERE worktree_id=?1 AND project=?2 AND path=?3
         AND revision=?4 AND key IS NULL",
    )?;
    for change in &batch.changes {
        if let Some(key) = &change.key {
            if batch.keys.1.contains(&change.file) {
                let file = &change.file;
                let row = params![run.worktree, file.project, file.path, batch.keys.0, key];
                keyed.execute(row)?;
            }
            failures.applied(&change.file, &change.states, key, &run.run_id, batch.at);
        }
        writer.replace(tx, batch, change, &mut notes)?;
    }
    writer.setups(tx, batch, &mut notes)?;
    failures.save(tx)?;
    metadata::failed_load(tx, batch)?;
    remote::record(tx, batch)?;
    unresolved::record(tx, batch)?;
    let looks = again::remember(tx, batch, due)?;
    Ok((notes, looks))
}

/// `derive.ts::classify`. A peer's results row is never the local result key.
fn classify<'a>(
    outcome: Outcome,
    result: Option<&str>,
    key: Option<&str>,
    pending: Option<&'a str>,
) -> (&'static str, Option<&'a str>) {
    if result.is_some() && result == key {
        ("current", None)
    } else if pending.is_some() {
        ("pending", pending)
    } else if outcome == Outcome::Unknown {
        ("unknown", None)
    } else {
        ("stale", None)
    }
}
