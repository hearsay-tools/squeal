//! Submitted registrations the thread has not taken yet: one per root (a
//! root's limits are prepared once), pruned of retired roots at every
//! submission, so at most the clone's live registrations however long the
//! agent stays in slow I/O.

use std::collections::BTreeMap;

use squeal_scheduler::capacity::Root;

use super::super::Worktree;

#[derive(Default)]
pub(super) struct Queue(BTreeMap<Root, Worktree>);

impl Queue {
    pub(super) fn push(&mut self, root: Root, worktree: Worktree) {
        self.0.insert(root, worktree);
    }

    /// Takes out the worktrees of roots that are no longer live, for the
    /// caller to drop outside its lock.
    pub(super) fn prune(&mut self, mut live: impl FnMut(Root) -> bool) -> Vec<Worktree> {
        let gone: Vec<Root> = self.0.keys().copied().filter(|r| !live(*r)).collect();
        (gone.iter()).filter_map(|r| self.0.remove(r)).collect()
    }

    pub(super) fn take(&mut self) -> Vec<(Root, Worktree)> {
        std::mem::take(&mut self.0).into_iter().collect()
    }

    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
