//! 032-1076. A background run ends when a stored pass turned up for each file
//! that it has left. The first tests of a new worktree make folders that keys
//! of many others name. Then the passes of another worktree count here too, and
//! what the run still did would be thrown away.
use super::*;

impl Entry {
    /// An edit has queued it, or somebody waits for this run.
    pub(super) fn is_asked(&self) -> bool {
        let by_somebody = self.requested || self.commit_asked || self.batch.is_some();
        by_somebody || self.by_edit || self.work.forced
    }
}

impl Scheduler {
    /// Somebody asks for this file. An open run of it then goes on to its end.
    pub fn note_awaited(&mut self, id: FileId) {
        for f in self.flights.values_mut() {
            f.asked |= f.selected.contains_key(&id);
        }
    }

    /// Whether this run has nothing left to do. `passed` says of a file that a
    /// stored pass stands at the key it has now.
    pub fn is_spent(&self, run: RunId, passed: impl Fn(FileId) -> bool) -> bool {
        let Some(f) = self.flights.get(&run) else {
            return false;
        };
        let open = self.hold.is_none() && f.cancelled.is_none() && !f.answered;
        let left = f.tier.files.len() - f.ended.len();
        if !open || f.asked || f.slot || f.tier.kind != Kind::Backlog || left == 0 {
            return false;
        }
        let mut left = f.tier.files.iter().filter(|id| !f.ended.contains(id));
        left.all(|&id| {
            let entry = self.files.get(&id);
            entry.is_some_and(|e| e.phase == Phase::Settled) && passed(id)
        })
    }

    /// No edit cuts it, so the background has no quiet time after it.
    pub fn end_spent(&mut self, run: RunId) {
        if let Some(f) = self.flights.get_mut(&run) {
            f.cancelled = Some(Cancel::Spent);
            self.pardon(run);
        }
    }
}
