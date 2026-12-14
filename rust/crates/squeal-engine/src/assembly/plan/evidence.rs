//! A portable key does not prove which local interpreter and import sources
//! produced a result. Only result ack may attach that evidence, never a scan.
use super::*;
use std::sync::Arc;

impl Inventory {
    pub(in crate::assembly) fn selection(&self, project: &str) -> Option<&Arc<str>> {
        self.admissions.get(project)?.local_selection()
    }

    pub(in crate::assembly) fn trusted(&self, id: FileId, k: &Known, key: &str) -> bool {
        !key.is_empty()
            && k.key.as_deref() == Some(key)
            && self.entries[&id].settled.as_ref()
                == self.selection(&self.names[id.project as usize])
            && !k.states.is_empty()
            && k.states.iter().all(|s| s.outcome != Outcome::Unknown)
    }

    pub(in crate::assembly) fn record_selection(&mut self, f: &Flight, batch: &ResultBatch) {
        for (file, id) in batch.files.iter().zip(&f.tier.files) {
            // Outcomes::ack retains the preceding known result for empty states.
            if !file.states.is_empty()
                && let Some(entry) = self.entries.get_mut(id)
            {
                entry.settled = f.selection.clone();
            }
        }
    }
}
