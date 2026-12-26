//! A portable key does not prove which local interpreter and import sources
//! produced a result. Only result ack may attach that evidence, never a scan.
use super::*;
use crate::outcomes::Decision;
use squeal_scheduler::Kind;
use std::sync::Arc;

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
    pub(in crate::assembly) fn run_again(&mut self, files: Vec<Work>, kind: Kind) {
        for work in files {
            if !matches!(self.scheduler.state(work.id), Some((_, Phase::Settled))) {
                continue;
            }
            let origin = match kind {
                Kind::Edit | Kind::Turn => Origin::Edit,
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

// Like durationOf in scheduler/files.ts: older file checks held only overhead.
pub(in crate::assembly) fn duration(known: &Known) -> Option<u64> {
    let mut file = 0_f64;
    let mut cases = 0_f64;
    let mut measured = false;
    for state in &known.states {
        if let Some(ms) = state.duration_ms {
            measured = true;
            match state.check {
                Check::File => file = file.max(ms),
                Check::Test(_) => cases += ms,
            }
        }
    }
    measured.then(|| file.max(cases).ceil() as u64)
}
