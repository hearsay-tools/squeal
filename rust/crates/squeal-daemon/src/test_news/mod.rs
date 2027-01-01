//! One bounded main-store read. Nothing here opens a connection or mutates a view.
mod asks;
mod attribution;
mod budget;
pub(crate) mod cache;
mod changes;
mod concerned;
mod evidence;
mod images;
#[cfg(test)]
mod parity;
mod proof;
mod records;
#[cfg(feature = "dev-harness")]
mod reread;
mod rows;
mod told;

use crate::consumers::{Entry, Pin, View};
#[cfg(test)]
pub(crate) use budget::LATE;
pub(crate) use budget::{Budget, FILES, within};
pub(crate) use concerned::regression;
#[cfg(feature = "daemon-allocator")]
pub(crate) use concerned::{Owed, no_regression, owed};
#[cfg(feature = "dev-harness")]
pub use reread::reread;
use rusqlite::{Error, Result, Transaction};
use squeal_engine::outcomes::Outcome;
use squeal_hooks::news::{self, CheckId, Mark};
use squeal_json::JsString;
use squeal_store::repos::TestFileRef;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, Weak};
pub(crate) use told::{Movement, Told, changed};

pub(crate) use concerned::Rest;

use crate::registration::evidence::Evidence;

/// Classification against the recorded inventory only. Never a live validity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordedClass {
    Matched,
    Pending,
    Stale,
    Unknown,
}

/// Only verified whole-file results, shared between failing siblings. Never
/// authority for a current key or for a shared results row.
pub(crate) struct Producer {
    pub run: squeal_engine::outcomes::Provenance,
    pub at: i64,
    pub remote: Option<String>,
}

struct Member {
    id: i64,
    // Told-only identities are still addressable for removals.
    state: Option<usize>,
}

pub struct Read {
    prior: View,
    rows: std::sync::Arc<Collected>,
    guard: Guard,
    /// News that this read counts and does not read, for its cost (032-662).
    rest: Rest,
    /// It left out first passes, which the mark tells (032-685).
    passes: bool,
    /// The states as an answer of the engine makes them: current are those of
    /// the files that it names, and no other (032-715).
    confirmed: Option<Vec<news::State>>,
    at: i64,
    pub installed: Option<bool>,
}

struct Collected {
    view: Vec<news::View>,
    states: Vec<news::State>,
    ids: HashMap<Identity, Member>,
    producers: HashMap<usize, std::sync::Arc<Producer>>,
    mark: Option<Mark>,
    changes: Option<news::Changes>,
    // None is an assertion of a match still awaiting a local witness.
    stored: Vec<Option<RecordedClass>>,
    history_keys: Vec<(TestFileRef, Option<String>)>,
    fresh: bool,
    revision: i64,
    /// The digest of `rows::prior` alone: all of the read that a write to
    /// consumer rows can change.
    told: [u8; 32],
    /// As built. A `Read` has its own, for the epoch it was read in.
    guard: Guard,
    pub installed: Option<bool>,
    withheld: HashSet<TestFileRef>,
}

/// Consumer evidence only. Do not revalidate the state at receipt time.
pub struct Prepared {
    pub view: View,
    pub updates: Vec<(i64, Option<Entry>)>,
    /// `Some(at)` calls `commit_complete` at that time, otherwise `commit`.
    pub advance: Option<i64>,
    pub guard: Guard,
}

#[derive(Clone)]
pub struct Guard {
    pin: Pin,
    digest: [u8; 32],
    /// Without the walks of failing files, for the news of a tool hook. The
    /// mark that the same guard compares holds them (032-571).
    marked: bool,
    /// The files that were read, where it is not all of them (032-577).
    files: Option<Arc<HashSet<TestFileRef>>>,
    /// Beside `files`, what a message counts of all others: see `cache::others`.
    #[cfg(test)]
    others: Option<[u8; 32]>,
    /// These are told by the mark, which no digest compares.
    births: Option<concerned::Births>,
    /// The checks that get their own row with that mark, and are no pass. None:
    /// nothing was read, and the births alone decide.
    given: Vec<i64>,
    /// Where it was read. There every fact of the read still holds.
    epoch: Weak<cache::Epoch>,
    /// Where the digest was found equal last. That says nothing of the facts
    /// that other guards of the same read compare.
    equal: Arc<Mutex<Weak<cache::Epoch>>>,
}

impl Guard {
    fn new(pin: &Pin, marked: bool) -> Self {
        Self {
            pin: pin.clone(),
            digest: [0; 32],
            marked,
            files: None,
            #[cfg(test)]
            others: None,
            births: None,
            given: vec![],
            epoch: Default::default(),
            equal: Default::default(),
        }
    }

    /// As `revalidate`. Results that no reader could take are other results.
    pub(crate) fn holds(&self, tx: &Transaction<'_>) -> Result<bool> {
        match self.revalidate(tx) {
            Err(Error::InvalidQuery) => Ok(false),
            held => held,
        }
    }

    pub(crate) fn unchanged(&self, tx: &Transaction<'_>) -> bool {
        crate::writer::epoch(tx).is_some_and(|e| Weak::ptr_eq(&self.epoch, &Arc::downgrade(&e)))
    }

    #[cfg(test)]
    pub(crate) fn same_digest(&self, other: &Self) -> bool {
        self.digest == other.digest
    }

    /// For an immediate action, inside its writer job, before any changes. The
    /// caller separately fences the engine projection, turn and other stores.
    pub fn revalidate(&self, tx: &Transaction<'_>) -> Result<bool> {
        let epoch = crate::writer::epoch(tx).map(|e| Arc::downgrade(&e));
        let mut equal = self.equal.lock().unwrap();
        if let Some(e) = &epoch
            && (Weak::ptr_eq(&self.epoch, e) || Weak::ptr_eq(&equal, e))
        {
            return Ok(true);
        }
        if let Some(births) = self.births
            && !births.plain(tx, &self.pin, &self.given)?
        {
            return Ok(false);
        }
        if self.births.is_some() && self.given.is_empty() {
            return Ok(true);
        }
        match cache::digest(tx, self) {
            Ok(now) if now == self.digest => {
                // The writer that follows then need not hold the store for it.
                *equal = epoch.unwrap_or_default();
                Ok(true)
            }
            Ok(_) => Ok(false),
            Err(Error::QueryReturnedNoRows) => Ok(false), // Pin replaced or removed.
            Err(e) => Err(e),
        }
    }
}

/// `None` reads history only. `Some` must be the complete, reconciled,
/// nonquiet projection for this pin. Discard a failed read, never plan a prefix.
pub fn read(tx: &Transaction<'_>, pin: &Pin, at: i64, proof: Option<&Evidence>) -> Result<Read> {
    let read = cache::project(tx, pin, at, proof, None, false)?;
    if !read.withheld().is_empty() {
        return Err(Error::InvalidQuery);
    }
    Ok(read)
}

type Identity = (u8, JsString, JsString, Option<JsString>);
fn identity(c: &CheckId) -> Identity {
    match c {
        CheckId::Test {
            project,
            test_path,
            full_name,
        } => (
            0,
            project.clone(),
            test_path.clone(),
            Some(full_name.clone()),
        ),
        CheckId::File { project, test_path } => (1, project.clone(), test_path.clone(), None),
        CheckId::Setup { project, test_path } => (2, project.clone(), test_path.clone(), None),
    }
}

impl Read {
    /// Same check order as read_worktree_states, including file and setup failures.
    pub(crate) fn failures(&self) -> impl Iterator<Item = (i64, &news::State, Option<&Producer>)> {
        self.rows
            .states
            .iter()
            .enumerate()
            .filter(|(_, s)| s.seen.outcome == news::Outcome::Fail)
            .map(|(i, s)| {
                (
                    self.rows.ids[&identity(&s.check)].id,
                    s,
                    self.rows.producers.get(&i).map(AsRef::as_ref),
                )
            })
    }

    /// The files whose lists it read, to say what changed among their imports.
    pub(crate) fn listed(&self) -> HashSet<TestFileRef> {
        let states = self.rows.states.iter();
        let read = states.filter(|s| s.evidence.closure.is_some());
        read.map(|s| {
            let (_, project, path, _) = identity(&s.check);
            TestFileRef::new(project.to_string_lossy(), path.to_string_lossy())
        })
        .collect()
    }

    /// Compare a registration to the paired live read of the same Main rows.
    /// A history read must have verified every claimed match before saving.
    /// The digest includes the prior consumer, ledger, keys and local runs.
    pub(crate) fn registration_digest(&self, pin: &Pin, live: bool) -> Option<[u8; 32]> {
        let guard = &self.guard;
        if self.rows.fresh != live || guard.pin != *pin || guard.marked || !self.whole() {
            return None;
        }
        if !live
            && (self.rows.stored.len() != self.rows.states.len()
                || self.rows.stored.iter().any(Option::is_none))
        {
            return None;
        }
        Some(guard.digest)
    }

    /// Stop policy only, indexed exactly like snapshot.states. Require a local
    /// whole-file witness for file and test matches. A setup needs an own
    /// observation at this revision. A stale row or retry is not a match.
    pub(crate) fn recorded_stop(&self) -> Result<Vec<RecordedClass>> {
        if self.rows.fresh || self.rows.stored.len() != self.rows.states.len() {
            return Err(Error::InvalidQuery);
        }
        self.rows
            .stored
            .iter()
            .zip(&self.rows.states)
            .map(|(c, s)| match c {
                None if s.evidence.unproved => Some(RecordedClass::Unknown),
                c => *c,
            })
            .collect::<Option<_>>()
            .ok_or(Error::InvalidQuery)
    }

    /// Inventory in this history-only snapshot, including explicit null keys.
    /// Absence of a row is different from a row without a key.
    pub(crate) fn history_keys(&self) -> &[(TestFileRef, Option<String>)] {
        &self.rows.history_keys
    }

    pub fn snapshot<'a>(&'a self, roots: &'a news::TempRoots) -> news::Snapshot<'a> {
        news::Snapshot {
            roots,
            fresh: self.rows.fresh || self.confirmed.is_some(),
            changes: self.rows.changes.as_ref(),
            revision: self.rows.revision,
            at: self.at,
            view: &self.rows.view,
            states: self.confirmed.as_ref().unwrap_or(&self.rows.states),
            mark: self.rows.mark,
            high_mark: self.prior.high(),
            passes: self.passes,
        }
    }

    /// After `Told::confirmed_by`, and for a message about these files alone.
    pub(crate) fn confirm(&mut self, answer: &Evidence) {
        let mut states = self.rows.states.clone();
        for file in answer.files.iter().filter(|f| f.current) {
            let of_file = |s: &&mut news::State| match &s.check {
                CheckId::Test {
                    project, test_path, ..
                }
                | CheckId::File { project, test_path } => {
                    *project == *file.project && *test_path == *file.path
                }
                CheckId::Setup { .. } => false,
            };
            for state in states.iter_mut().filter(of_file) {
                state.validity = news::Validity::Current;
                state.evidence.current_key = file.verified_key().map(str::to_owned);
                let run = file.known.as_ref().map(|k| k.run.run_id.as_str());
                if state.evidence.current_run.as_deref() != run {
                    state.evidence.current_run = None;
                }
            }
        }
        self.confirmed = Some(states);
    }

    /// Files with a result that is not told, from before another worktree's run
    /// extended their inputs. Their next key decides if it is still true: only
    /// a message that leaves them out does not wait for that.
    pub(crate) fn withheld(&self) -> &HashSet<TestFileRef> {
        &self.rows.withheld
    }

    pub(crate) fn rest(&self) -> &Rest {
        &self.rest
    }

    /// Read every file, not only those that a message can speak of.
    pub(crate) fn whole(&self) -> bool {
        self.guard.files.is_none()
    }

    pub fn guard(&self) -> &Guard {
        &self.guard
    }

    /// Translate the planner's exact effects, not a second plan at vote time.
    pub fn prepare(self, patch: news::Patch) -> Result<Prepared> {
        let mut updates = Vec::new();
        let mut used = HashSet::new();
        for v in patch.writes {
            let member = self
                .rows
                .ids
                .get(&identity(&v.check))
                .ok_or(Error::InvalidQuery)?;
            let state = &self.rows.states[member.state.ok_or(Error::InvalidQuery)?];
            let id = member.id;
            let unknown = state.evidence.unproved && v.seen.outcome == news::Outcome::Unknown;
            if v.told_at < self.at || (state.seen != v.seen && !unknown) || !used.insert(id) {
                return Err(Error::InvalidQuery);
            }
            let fingerprint = v
                .seen
                .fingerprint
                .map(|fp| fp.as_str().map(str::to_owned).ok_or(Error::InvalidQuery))
                .transpose()?;
            let outcome = match v.seen.outcome {
                news::Outcome::Pass => Outcome::Pass,
                news::Outcome::Fail => Outcome::Fail,
                news::Outcome::Skip => Outcome::Skip,
                news::Outcome::Unknown => Outcome::Unknown,
            };
            updates.push((
                id,
                Some(Entry {
                    outcome,
                    fingerprint,
                    told_at: v.told_at,
                }),
            ));
        }
        for c in patch.removals {
            let key = identity(&c);
            let member = self.rows.ids.get(&key).ok_or(Error::InvalidQuery)?;
            let id = member.id;
            if member.state.is_some() || !self.prior.stored().contains_key(&id) || !used.insert(id)
            {
                return Err(Error::InvalidQuery);
            }
            updates.push((id, None));
        }
        for (id, entry) in self.rest.checks {
            if !used.insert(id) {
                return Err(Error::InvalidQuery);
            }
            updates.push((id, Some(entry)));
        }
        // Beside news that it only counts there can be first results that are no
        // pass, in files that nobody read. Then the first passes stay owed.
        let advance = patch.advance.filter(|_| self.rest.files.is_empty());
        if let Some(mark) = advance {
            if Some(mark.mark) != self.prior.high() || mark.at != self.at {
                return Err(Error::InvalidQuery);
            }
            // The mark tells every new pass, so none is held with the answer.
            for s in &self.rows.states {
                let id = self.rows.ids[&identity(&s.check)].id;
                if s.seen.outcome != news::Outcome::Pass
                    && self.prior.told(id).is_none()
                    && !used.contains(&id)
                {
                    return Err(Error::InvalidQuery);
                }
            }
        }
        Ok(Prepared {
            view: self.prior,
            updates,
            advance: advance.map(|m| m.at),
            guard: self.guard,
        })
    }
}
