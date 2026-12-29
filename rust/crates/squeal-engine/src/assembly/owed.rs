//! 032-394 (011 C4 as amended for 011-33 and 011-491; 0.1.812
//! `releaseRunning`, `handover`, `keepPredecessorRows`): work a retired
//! engine selected or queued and did not finish. It never becomes a claim, a
//! promotion or idle-delivery debt. No SQL: the journal reads and writes rows.
//!
//! A predecessor's `queued` row is debt at no particular key: a revision may
//! have withdrawn its key. Only this engine's complete inventory resolves it,
//! with the planner's own hit decision. A hit, a delisting or a file that can
//! save no result here (0.1.812 `requeueFile` skips an unkeyed file) settles it;
//! a miss runs once and stays `queued` at that key until dispatch. A
//! tentative or incomplete inventory proves neither: the debt stays, and
//! never schedules anything.
use super::*;
use crate::keying::FileKey;

/// One file's debt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Debt {
    /// A predecessor's `queued` row, or a failure of another worktree, not yet
    /// resolved by a complete inventory.
    Inherited,
    /// Enqueued by its first proven miss, at this key, until it runs.
    Queued(String),
}

/// What a complete inventory proves about inherited debt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Hit,
    Miss,
    /// It saves no key, and a later list says the same: positively not owed.
    Ineligible,
    /// Tentative or incomplete: still unknown, never a reason to run.
    Unresolved,
}

/// One selection of a flight whose claim the writer may have published.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claimed {
    pub file: TestFileRef,
    pub key: String,
    /// The writer settles the file only on this run's own accepted result.
    pub run: String,
}

/// What a retiring engine still owes.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Handover {
    pub claimed: Vec<Claimed>,
    /// Queued or unsent work, and debt enqueued but not yet run, by key.
    pub queued: Vec<(TestFileRef, String)>,
    /// Unresolved inherited debt: kept `queued` at whatever key its row has.
    pub inherited: Vec<TestFileRef>,
}

impl WorktreeEngine {
    /// Before the first step: this worktree's rows left `queued`. At a first
    /// listing: failures of other worktrees, which a run here confirms or not
    /// (001-170), also where a start looks up only (032-651).
    pub fn owe(&mut self, files: impl IntoIterator<Item = TestFileRef>) {
        for f in files {
            self.owed.entry(f).or_insert(Debt::Inherited);
        }
    }

    /// The planner's cache decision (`publish`), shared with debt.
    pub(super) fn hit(
        &self,
        next: &Inventory,
        id: FileId,
        file: &TestFileRef,
        key: &FileKey,
    ) -> bool {
        let known = self.outcomes.known(&self.ledger, file);
        next.keyed(id, key, self.tentative_inventory(), known)
            && known.is_some_and(|k| next.trusted(id, k, &key.key))
    }

    fn verdict(&self, next: &Inventory, id: FileId, file: &TestFileRef, key: &FileKey) -> Verdict {
        if self.tentative_inventory() {
            Verdict::Unresolved
        } else if self.hit(next, id, file, key) {
            Verdict::Hit
        } else {
            match next.saving(id, key, false) {
                Saving::Yes => Verdict::Miss,
                Saving::NotYet(_) => Verdict::Unresolved,
                Saving::Elsewhere | Saving::Never(_) => Verdict::Ineligible,
            }
        }
    }

    /// Before ack, a pending inventory's peer candidate may still be
    /// adopted; `candidates` leaves such a file to the planner.
    fn inherited_owed(&self, file: &TestFileRef, candidates: bool) -> bool {
        if self.tentative_inventory() {
            return true;
        }
        let next = self.publishing.as_ref().unwrap_or(&self.inventory);
        let Some(index) = &next.index else {
            return true;
        };
        let (Some(id), Some(key)) = (next.id(&self.ledger, file), index.get(&self.ledger, file))
        else {
            return next.partial;
        };
        (!candidates || !self.remote.lookup.inherited.contains_key(file))
            && matches!(
                self.verdict(next, id, file, key),
                Verdict::Miss | Verdict::Unresolved
            )
    }

    /// Enqueued debt not yet run at `key`: its phase, or Queued when the
    /// scheduler holds nothing. A running claim belongs to its flight. An
    /// acknowledged unknown answer (timeout, crash, unstable thrice) ends it
    /// as it ends ordinary work: no new attempt at every later start.
    fn unrun(&self, file: &TestFileRef, key: &str) -> Option<Phase> {
        let id = self.inventory.id(&self.ledger, file)?;
        match self.scheduler.state(id) {
            Some((w, phase @ (Phase::Queued | Phase::Running(_)))) if w.key == key => Some(phase),
            Some(_) => None,
            None => Some(Phase::Queued),
        }
    }

    /// An existing witness cannot prove a local installation. A retained hit
    /// can only pay an ordinary queued miss, never a request or a live run.
    pub fn can_pay_with_retained(&self, file: &TestFileRef, answer: &Known) -> bool {
        let Some(Debt::Queued(key)) = self.owed.get(file) else {
            return false;
        };
        let next = self.publishing.as_ref().unwrap_or(&self.inventory);
        let Some(id) = next.id(&self.ledger, file) else {
            return false;
        };
        !self.tentative_inventory()
            && next.selection(&file.project).is_none()
            && self
                .scheduler
                .background_queue(id, key, self.ledger.number() as u64)
            && next.key(&self.ledger, file) == key
            && next.trusted(id, answer, key)
            && self.whole(key, answer)
            && self.counts_here(answer)
    }

    /// For an inventory capture: keep this row `queued` at the key it is
    /// written with (None included, never a fabricated one). A live claim
    /// still wins with `running`. Inherited debt a pending peer candidate
    /// may settle is left unmarked: if the writer rejects it, the miss is
    /// enqueued at publish and handed over at retirement.
    pub fn owes(&self, file: &TestFileRef, key: Option<&str>) -> bool {
        match self.owed.get(file) {
            None => false,
            Some(Debt::Inherited) => self.inherited_owed(file, true),
            // Dispatched but unsettled stays owed: a relist before its
            // claim (or without claims) must not write a NULL window.
            Some(Debt::Queued(k)) => {
                key == Some(k.as_str())
                    && matches!(self.unrun(file, k), Some(Phase::Queued | Phase::Running(_)))
                    // A pass taken while running could not settle the flight.
                    // After cancellation, publish will cache it without another
                    // lookup. Capture must make the same decision before ack.
                    && !self.outcomes.known(&self.ledger, file).is_some_and(|answer| self.can_pay_with_retained(file, answer))
            }
        }
    }

    /// In `publish`, for a file the planner did not cache: whether a
    /// complete inventory proves inherited debt a miss. See [`consume`].
    pub(super) fn owed_miss(
        &self,
        next: &Inventory,
        id: FileId,
        file: &TestFileRef,
        key: &FileKey,
    ) -> bool {
        self.owed.get(file) == Some(&Debt::Inherited)
            && self.verdict(next, id, file, key) == Verdict::Miss
    }

    /// After a complete (not tentative) publication. Inherited debt it
    /// proves a hit, delisted or ineligible is settled; unresolved stays.
    /// Enqueued debt ends when the file settles, moves key or is delisted:
    /// a new key's miss is that key's own work (395).
    pub(super) fn settle_owed(&mut self, next: &Inventory) {
        let index = next.index.as_ref();
        let settled: Vec<_> = self
            .owed
            .iter()
            .filter(|(file, debt)| {
                let listed = next
                    .id(&self.ledger, file)
                    .zip(index.and_then(|i| i.get(&self.ledger, file)));
                let Some((id, key)) = listed else {
                    return !next.partial;
                };
                match debt {
                    Debt::Inherited => self.verdict(next, id, file, key) != Verdict::Unresolved,
                    Debt::Queued(k) => {
                        *k != key.key
                            || matches!(self.scheduler.state(id),
                                Some((w, Phase::Settled | Phase::Unknown)) if w.key == *k)
                    }
                }
            })
            .map(|(file, _)| file.clone())
            .collect();
        for file in settled {
            self.owed.remove(&file);
        }
    }

    /// Before shutdown. The writer settles a claimed file only on its own
    /// run's committed result, even when that result's ack was lost.
    pub fn handover(&self) -> Handover {
        let mut out = Handover::default();
        for f in self.flights.iter() {
            // A stop's cancel bars the whole flight: bars are not completion.
            for (&id, file) in f.tier.files.iter().zip(&f.files) {
                let Some(work) = self.scheduler.selected(f.tier.id, id) else {
                    continue;
                };
                // The store remembers a second look itself (032-904).
                if work.second {
                    continue;
                }
                if f.unsent.is_some() {
                    out.queued.push((file.clone(), work.key.clone()));
                } else {
                    out.claimed.push(Claimed {
                        file: file.clone(),
                        key: work.key.clone(),
                        run: f.run.clone(),
                    });
                }
            }
        }
        // A resting file can still owe an edit its run (032-585).
        for w in self.scheduler.queued().chain(self.scheduler.resting()) {
            if self.inventory.contains(w.id) && !w.second {
                out.queued
                    .push((self.inventory.file(&self.ledger, w.id), w.key.clone()));
            }
        }
        if let Some(before) = &self.first.before {
            for w in self
                .first
                .queue
                .owed()
                .filter(|w| before.contains(w.id) && !w.second)
            {
                out.queued
                    .push((before.file(&self.ledger, w.id), w.key.clone()));
            }
        }
        // Indexed membership: one pass over each list, however many files.
        let named: HashSet<&TestFileRef> = (out.claimed.iter().map(|c| &c.file))
            .chain(out.queued.iter().map(|(f, _)| f))
            .collect();
        let mut owed = vec![];
        for (file, debt) in &self.owed {
            if named.contains(file) {
                continue;
            }
            match debt {
                Debt::Inherited if self.inherited_owed(file, false) => {
                    out.inherited.push(file.clone());
                }
                Debt::Queued(k) if self.unrun(file, k).is_some() => {
                    owed.push((file.clone(), k.clone()));
                }
                _ => {}
            }
        }
        out.queued.extend(owed);
        out
    }
}

/// A proven miss consumes inherited debt once: it is enqueued at this key
/// and stays owed there until it runs. A tentative inventory's provisional
/// hit is no result, so the miss never coalesces into it.
pub(super) fn consume(
    owed: &mut HashMap<TestFileRef, Debt>,
    scheduler: &mut Scheduler,
    id: FileId,
    file: &TestFileRef,
    key: &str,
) {
    if matches!(scheduler.state(id), Some((w, Phase::Settled)) if w.key == key) {
        scheduler.forget(id);
    }
    owed.insert(file.clone(), Debt::Queued(key.to_owned()));
}
