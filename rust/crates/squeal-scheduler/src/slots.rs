//! Reuse order only for an uninterrupted drain of one local backlog lane.
//! Every queued file is ready, takes a whole slot and is blocked by exactly
//! the same lane-wide limits. A refusal drops the lane for this step, so the
//! existing planner need only consider its head. Never cache an admission.
use super::*;
use std::ops::{Deref, DerefMut};

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct Files {
    entries: BTreeMap<FileId, Entry>,
    /// Best last. While present, no rests and no queued edits, groups,
    /// many, second looks, named batches, remote routes or time barriers.
    order: Option<Vec<FileId>>,
}

impl Deref for Files {
    type Target = BTreeMap<FileId, Entry>;

    fn deref(&self) -> &Self::Target {
        &self.entries
    }
}

// Even an unsuccessful mutable lookup drops the order. The only mutations
// that can keep it are start and accept below. Neither lends out &mut Entry.
impl DerefMut for Files {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.order = None;
        &mut self.entries
    }
}

impl Files {
    pub fn start(&mut self, id: &FileId, run: RunId, kind: Kind) -> Work {
        if let Some(order) = &mut self.order
            && (kind != Kind::Backlog || order.pop() != Some(*id))
        {
            self.order = None;
        }
        let entry = self.entries.get_mut(id).unwrap();
        let selected = entry.work.clone();
        entry.phase = Phase::Running(run);
        if matches!(kind, Kind::Backlog | Kind::Turn) {
            entry.takes_its_turn();
        }
        selected
    }

    pub fn accept(&mut self, id: &FileId, run: RunId) {
        if let Some(entry) = self.entries.get_mut(id)
            && entry.phase == Phase::Running(run)
        {
            entry.phase = Phase::Settled;
            entry.batch = None;
            entry.explicit = false;
        }
    }

    pub fn indexed(&self) -> bool {
        self.order.is_some()
    }

    pub fn head(&self) -> Option<&Entry> {
        self.order.as_ref()?.last().map(|id| &self.entries[id])
    }
}

impl Scheduler {
    pub(super) fn prepare_slots(&mut self) {
        if !self.quiet.is_empty() || !self.waiting.is_empty() || self.turns.batch_turn {
            self.files.order = None;
        } else if !self.files.indexed() && self.flights.is_empty() {
            // Never rebuild around a flight: an old run can still own a
            // rekeyed file. Once built, only starts from this order survive.
            self.files.order = self.slot_order();
        }
    }

    fn slot_order(&self) -> Option<Vec<FileId>> {
        let mut due = Vec::new();
        let mut lane = None;
        for entry in self.files.values() {
            if entry.rest.is_some() {
                return None;
            }
            if entry.phase != Phase::Queued {
                continue;
            }
            let w = &entry.work;
            if entry.origin != Origin::Backlog
                || entry.batch.is_some()
                || entry.ready_at != 0
                || w.group.is_some()
                || w.slot != Some(1)
                || w.many
                || w.second
                || w.remote()
                || *lane.get_or_insert(w.lane) != w.lane
            {
                return None;
            }
            due.push(entry);
        }
        due.sort_unstable_by_key(|e| e.order());
        // Taking back files from another scheduler can duplicate even seq.
        // Preserve the full planner's unstable tie order on every step.
        if due.windows(2).any(|p| p[0].order() == p[1].order()) {
            return None;
        }
        Some(due.into_iter().rev().map(|e| e.work.id).collect())
    }
}
