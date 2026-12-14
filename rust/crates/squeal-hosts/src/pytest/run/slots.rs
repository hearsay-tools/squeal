//! Like slotPool(root, project) in the TS host. A caller can instead supply
//! its own capped ProcessPoolSlots. Both return one-based permit numbers.
use crate::process::pool::ProcessPoolSlots;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Mutex,
};

type Key = (PathBuf, String);
pub(super) struct ProjectSlots {
    pub key: Key,
    pub max: Option<usize>,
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
