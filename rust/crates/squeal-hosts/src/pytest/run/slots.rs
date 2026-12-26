//! Like slotPool(root, project) in the TS host. A caller can instead supply
//! its own capped ProcessPoolSlots. Both return one-based permit numbers.
use super::super::{Project, real};
use crate::process::pool::ProcessPoolSlots;
use squeal_worktree::WorktreeEnv;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Mutex,
};

type Key = (PathBuf, String);
pub struct ProjectSlots {
    key: Key,
    max: Option<usize>,
}
impl ProjectSlots {
    /// Of all runs of this project in this process, here or in a container.
    pub fn of(tree: &WorktreeEnv, project: &Project) -> Self {
        Self {
            key: (real(tree.root()), project.name.clone()),
            max: project.slot_max,
        }
    }
    pub fn at_most(self, max: usize) -> Self {
        let max = self.max.map_or(max, |own| own.min(max));
        Self {
            max: Some(max),
            ..self
        }
    }
}

static HELD: Mutex<BTreeMap<Key, BTreeSet<usize>>> = Mutex::new(BTreeMap::new());

impl ProcessPoolSlots for ProjectSlots {
    fn try_acquire(&self) -> Option<usize> {
        let mut pools = HELD.lock().unwrap();
        let held = pools.entry(self.key.clone()).or_default();
        let slot = (1..=self.max.unwrap_or(usize::MAX)).find(|n| !held.contains(n))?;
        held.insert(slot);
        Some(slot)
    }

    fn release(&self, slot: usize) {
        let mut pools = HELD.lock().unwrap();
        let held = pools.get_mut(&self.key).unwrap();
        held.remove(&slot);
        if held.is_empty() {
            pools.remove(&self.key);
        }
    }
}
