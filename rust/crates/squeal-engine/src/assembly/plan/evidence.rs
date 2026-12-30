//! A portable key does not prove which local interpreter and import sources
//! produced a result. A result ack attaches that evidence. So does taking over
//! a stored result (032-736): its key names the interpreter's path and version,
//! the packages, entry points and `.pth` files that the listing read. It does
//! not name the bytes of the interpreter or of a module that a `.pth` file
//! imports. `Installs` refuses where this engine saw those differ. Between two
//! worktrees they are a limit, as in the TypeScript daemon. So they are for a
//! result that a restart brings back (032-741). A scan attaches nothing else.
use super::*;
use crate::outcomes::{self, Decision};
use squeal_scheduler::Kind;
use std::sync::Arc;

/// The local install that each environment hash was seen with, or None once
/// there was a second one. Such a hash does not tell which of the two a stored
/// result is of.
#[derive(Default)]
pub(in crate::assembly) struct Installs(HashMap<String, Option<Arc<str>>>);
impl Installs {
    /// `install` is None for a runner that has no local selection.
    pub fn note(&mut self, hash: &str, install: Option<&Arc<str>>) {
        let Some(install) = install else { return };
        match self.0.get_mut(hash) {
            Some(seen) if seen.as_ref() != Some(install) => *seen = None,
            Some(_) => (),
            None => {
                self.0.insert(hash.into(), Some(install.clone()));
            }
        }
    }
    pub fn one(&self, hash: &str) -> bool {
        self.0.get(hash).is_none_or(Option::is_some)
    }
}

/// The local selections of a result. None is a peer's or a container's, which
/// has no local one.
#[derive(Clone, Default)]
pub(in crate::assembly) struct Settled {
    /// Of the inventory that the run was sent from.
    pub sent: Option<Arc<str>>,
    /// Of the Python here, when a routed run came back and ran here.
    pub ran: Option<Arc<str>>,
}
impl Settled {
    pub fn is(&self, now: Option<&Arc<str>>) -> bool {
        match (&self.ran, now) {
            // What ran it is the proof, not what it was sent for (032-733).
            (Some(ran), Some(now)) => ran == now,
            _ => self.sent.as_ref() == now,
        }
    }
}

impl Inventory {
    pub(in crate::assembly) fn selection(&self, project: &str) -> Option<&Arc<str>> {
        self.admissions.get(project)?.local_selection()
    }

    pub(in crate::assembly) fn trusted(&self, id: FileId, k: &Known, key: &str) -> bool {
        !key.is_empty()
            && k.key.as_deref() == Some(key)
            && self.entries[&id]
                .settled
                .is(self.selection(&self.names[id.project as usize]))
            && !k.states.is_empty()
            && k.states.iter().all(|s| s.outcome != Outcome::Unknown)
    }

    /// The stored result of this file stands, at the key of this inventory.
    pub(in crate::assembly) fn record_taken(&mut self, ledger: &Ledger, file: &TestFileRef) {
        let sent = self.selection(&file.project).cloned();
        if let Some(id) = self.id(ledger, file)
            && let Some(entry) = self.entries.get_mut(&id)
        {
            entry.settled = Settled { sent, ran: None };
        }
    }

    pub(in crate::assembly) fn record_selection(&mut self, f: &Flight, batch: &ResultBatch) {
        for (file, id) in batch.files.iter().zip(&f.tier.files) {
            // Outcomes::ack retains the preceding known result for empty states.
            if !file.states.is_empty()
                && let Some(entry) = self.entries.get_mut(id)
            {
                entry.settled = f.settled(file.remote.is_some());
            }
        }
    }
}

impl WorktreeEngine {
    /// A result that the start brought back stands at the key of this list, as
    /// one of another worktree does. Never where the daemon before still owed
    /// a run in the store: it may have seen the install change at this key. An
    /// orderly stop writes the whole queue there. A kill leaves only the files
    /// that were running, and loses the ones that only waited in the queue.
    /// A run here that has replaced it since is as good: `Installs` refuses it
    /// where the install moved at its key.
    pub(in crate::assembly) fn keep_restored(&mut self, next: &mut Inventory) {
        for file in self.owed.keys() {
            if let Some(path) = self.ledger.paths().lookup(file.path.as_bytes()) {
                self.restored.remove(&(file.project.clone(), path));
            }
        }
        // Only for the cost: without a local selection there is nothing to attach,
        // so later lists need not look at the file. A first part and a dormant
        // list never hold a pytest file, and a failed runner holds none.
        (self.restored).retain(|f| next.listed(f).is_none() || next.selection(&f.0).is_some());
        let index = next.index.as_ref().unwrap();
        let stands = |f: &(String, PathId)| {
            let id = next.listed(f)?;
            let file = next.file(&self.ledger, id);
            let key = index.get(&self.ledger, &file)?;
            let known = self.outcomes.known(&self.ledger, &file)?;
            (known.key.as_ref() == Some(&key.key)
                && self.stands_at(index, next.part(id), &f.0, key))
            .then_some(file)
        };
        let kept: Vec<_> = self.restored.iter().filter_map(stands).collect();
        for file in kept {
            next.record_taken(&self.ledger, &file);
        }
    }

    /// Its result is accepted, but the selection of its project moved while it
    /// ran. The publication left it to that run, which proves nothing for the
    /// new one (032-694).
    pub(in crate::assembly) fn outdated(&self, f: &Flight, batch: &ResultBatch) -> Vec<Work> {
        let files = batch.files.iter().zip(&f.tier.files);
        let old = files.filter(|(file, id)| {
            let now = self.inventory.selection(&file.file.project);
            file.decision == Decision::Accepted
                && f.selection.as_ref() != now
                && self.inventory.contains(**id)
                && !f.settled(file.remote.is_some()).is(now)
                && self.inventory.key(&self.ledger, &file.file) == file.key
        });
        old.map(|(file, &id)| self.work(&self.inventory, id, &file.file))
            .collect()
    }

    /// The files that nothing else has queued since.
    pub(in crate::assembly) fn run_again(&mut self, files: Vec<Work>, kind: Kind, many: bool) {
        for work in files {
            if !matches!(self.scheduler.state(work.id), Some((_, Phase::Settled))) {
                continue;
            }
            let origin = match kind {
                Kind::Edit | Kind::Turn => Origin::Edit,
                _ if many => Origin::Edit,
                _ => Origin::Backlog,
            };
            if self.tentative_inventory() || self.inventory.partial {
                // The next full listing decides.
                self.reschedule.insert(work.id, origin);
                continue;
            }
            self.scheduler.forget(work.id);
            self.scheduler.enqueue(self.now, work, origin);
        }
    }
}

pub(in crate::assembly) fn duration(known: &Known) -> Option<u64> {
    took(&known.states)
}

// Like durationOf in scheduler/files.ts: older file checks held only overhead.
pub(in crate::assembly) fn took(states: &[outcomes::State]) -> Option<u64> {
    let mut file = 0_f64;
    let mut cases = 0_f64;
    let mut measured = false;
    for state in states {
        if let Some(ms) = state.duration_ms {
            measured = true;
            match state.check {
                Check::Setup => unreachable!("setup in file results"),
                Check::File => file = file.max(ms),
                Check::Test(_) => cases += ms,
            }
        }
    }
    measured.then(|| file.max(cases).ceil() as u64)
}
