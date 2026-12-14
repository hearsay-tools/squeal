//! Like slotPool(root, project) in the TS host. A caller can instead supply
//! its own capped ProcessPoolSlots. Both return one-based permit numbers.
use crate::process::pool::ProcessPoolSlots;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Mutex,
};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct ProjectSlots(pub PathBuf, pub String);

static HELD: Mutex<BTreeMap<ProjectSlots, BTreeSet<usize>>> = Mutex::new(BTreeMap::new());

impl ProcessPoolSlots for ProjectSlots {
    fn try_acquire(&self) -> Option<usize> {
        let mut pools = HELD.lock().unwrap();
        let held = pools.entry(self.clone()).or_default();
        let slot = (1..).find(|n| !held.contains(n))?;
        held.insert(slot);
        Some(slot)
    }

    fn release(&self, slot: usize) {
        let mut pools = HELD.lock().unwrap();
        let held = pools.get_mut(self).unwrap();
        held.remove(&slot);
        if held.is_empty() {
            pools.remove(self);
        }
    }
}
