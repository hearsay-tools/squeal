//! One bounded main-store read. Nothing here opens a connection or mutates a view.
mod attribution;
mod budget;
mod changes;
mod evidence;
mod proof;
mod rows;

use crate::consumers::{Entry, Pin, View};
pub(crate) use budget::{Budget, FILES};
use rusqlite::{Error, Result, Transaction};
use squeal_engine::outcomes::Outcome;
use squeal_hooks::news::{self, CheckId, Mark};
use squeal_json::JsString;
use squeal_store::repos::TestFileRef;
use std::collections::{HashMap, HashSet};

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
    at: i64,
    revision: i64,
    guard: Guard,
    pub installed: Option<bool>,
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
}

impl Guard {
    #[cfg(test)]
    pub(crate) fn same_digest(&self, other: &Self) -> bool {
        self.digest == other.digest
    }

    /// For an immediate action, inside its writer job, before any changes. The
    /// caller separately fences the engine projection, turn and other stores.
    pub fn revalidate(&self, tx: &Transaction<'_>) -> Result<bool> {
        match proof::digest(tx, &self.pin) {
            Ok(now) => Ok(now == self.digest),
            Err(Error::QueryReturnedNoRows) => Ok(false), // Pin replaced or removed.
            Err(e) => Err(e),
        }
    }
}

/// `None` reads history only. `Some` must be the complete, reconciled,
/// nonquiet projection for this pin. Discard a failed read, never plan a prefix.
pub fn read(tx: &Transaction<'_>, pin: &Pin, at: i64, proof: Option<&Evidence>) -> Result<Read> {
    let mut budget = Budget::default();
    let wt = &pin.key().identity().worktree_id;
    let (prior, mark, revision) = rows::prior(tx, pin, &mut budget)?;
    let mut read = Read {
        prior,
        mark,
        revision,
        at,
        view: vec![],
        states: vec![],
        ids: HashMap::new(),
        producers: HashMap::new(),
        changes: None,
        stored: vec![],
        history_keys: vec![],
        fresh: proof.is_some(),
        installed: None,
        guard: Guard {
            pin: pin.clone(),
            digest: [0; 32],
        },
    };
    rows::collect(tx, pin, rows::Target::Full(&mut read), &mut budget)?;
    proof::verify(tx, wt, &mut read, &mut budget, proof)?;
    read.guard.digest = budget.finish();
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
        self.states
            .iter()
            .enumerate()
            .filter(|(_, s)| s.seen.outcome == news::Outcome::Fail)
            .map(|(i, s)| {
                (
                    self.ids[&identity(&s.check)].id,
                    s,
                    self.producers.get(&i).map(AsRef::as_ref),
                )
            })
    }

    /// Compare a registration to the paired live read of the same Main rows.
    /// A history read must have verified every claimed match before saving.
    /// The digest includes the prior consumer, ledger, keys and local runs.
    pub(crate) fn registration_digest(&self, pin: &Pin, live: bool) -> Option<[u8; 32]> {
        if self.fresh != live || self.guard.pin != *pin {
            return None;
        }
        if !live
            && (self.stored.len() != self.states.len() || self.stored.iter().any(Option::is_none))
        {
            return None;
        }
        Some(self.guard.digest)
    }

    /// Stop policy only, indexed exactly like snapshot.states. Require a local
    /// whole-file witness for *every* stored match. Setup and delisted checks
    /// cannot supply one. Neither a stale row nor a retry is itself a match.
    pub(crate) fn recorded_stop(&self) -> Result<Vec<RecordedClass>> {
        if self.fresh || self.stored.len() != self.states.len() {
            return Err(Error::InvalidQuery);
        }
        self.stored
            .iter()
            .copied()
            .collect::<Option<_>>()
            .ok_or(Error::InvalidQuery)
    }

    /// Inventory in this history-only snapshot, including explicit null keys.
    /// Absence of a row is different from a row without a key.
    pub(crate) fn history_keys(&self) -> &[(TestFileRef, Option<String>)] {
        &self.history_keys
    }

    pub fn snapshot<'a>(&'a self, roots: &'a news::TempRoots) -> news::Snapshot<'a> {
        news::Snapshot {
            roots,
            fresh: self.fresh,
            changes: self.changes.as_ref(),
            revision: self.revision,
            at: self.at,
            view: &self.view,
            states: &self.states,
            mark: self.mark,
            high_mark: self.prior.high(),
        }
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
                .ids
                .get(&identity(&v.check))
                .ok_or(Error::InvalidQuery)?;
            let state = &self.states[member.state.ok_or(Error::InvalidQuery)?];
            let id = member.id;
            if v.told_at != self.at || state.seen != v.seen || !used.insert(id) {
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
                    told_at: self.at,
                }),
            ));
        }
        for c in patch.removals {
            let key = identity(&c);
            let member = self.ids.get(&key).ok_or(Error::InvalidQuery)?;
            let id = member.id;
            if member.state.is_some() || !self.prior.stored().contains_key(&id) || !used.insert(id)
            {
                return Err(Error::InvalidQuery);
            }
            updates.push((id, None));
        }
        if let Some(mark) = patch.advance {
            if Some(mark.mark) != self.prior.high() || mark.at != self.at {
                return Err(Error::InvalidQuery);
            }
            // H elides new passes under the mark. View::commit_complete needs
            // them as input and compresses against the captured high mark.
            let before = updates.len();
            for s in &self.states {
                let id = self.ids[&identity(&s.check)].id;
                if self.prior.told(id).is_none() && !used.contains(&id) {
                    if s.seen.outcome != news::Outcome::Pass {
                        return Err(Error::InvalidQuery);
                    }
                    updates.push((
                        id,
                        Some(Entry {
                            outcome: Outcome::Pass,
                            fingerprint: None,
                            told_at: self.at,
                        }),
                    ));
                }
            }
            if updates.len() == before {
                return Err(Error::InvalidQuery);
            }
        }
        Ok(Prepared {
            view: self.prior,
            updates,
            advance: patch.advance.map(|m| m.at),
            guard: self.guard,
        })
    }
}
