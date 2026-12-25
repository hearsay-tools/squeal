//! 032-696. A part of the files comes first, and the queue of the others waits
//! beside it, not lost and not queued anew.
use super::*;
use std::collections::btree_map;

/// The files of `Scheduler::set_aside`.
#[derive(Default)]
pub struct Aside {
    files: BTreeMap<FileId, Entry>,
    waits: BTreeMap<FileId, (u64, u64)>,
    /// How long each group was put off. A group without files starts anew.
    spent: Vec<(u32, u64)>,
}
impl Aside {
    /// Work that still has to run, or that rests.
    pub fn owed(&self) -> impl Iterator<Item = &Work> {
        let owed = |e: &&Entry| e.phase == Phase::Queued || e.rest.is_some();
        self.files.values().filter(owed).map(|e| &e.work)
    }
}

impl Scheduler {
    /// Only these files may run until `take_back`. The others keep their place,
    /// their wait and their rest there. A file whose run is open stays too.
    pub fn set_aside(&mut self, stays: impl Fn(FileId) -> bool) -> Aside {
        let (aside, files) = std::mem::take(&mut self.files)
            .into_iter()
            .partition(|(id, e)| !stays(*id) && !matches!(e.phase, Phase::Running(_)));
        self.files = files;
        let (waits, left) = std::mem::take(&mut self.waits)
            .into_iter()
            .partition(|(id, _)| self.files.contains_key(id));
        self.waits = waits;
        Aside {
            files: aside,
            waits: left,
            spent: self.groups.iter().map(|(&id, g)| (id, g.spent)).collect(),
        }
    }

    /// What was decided for a file meanwhile stays.
    pub fn take_back(&mut self, aside: Aside) {
        for (id, entry) in aside.files {
            if let btree_map::Entry::Vacant(e) = self.files.entry(id) {
                e.insert(entry);
                if let Some(wait) = aside.waits.get(&id) {
                    self.waits.insert(id, *wait);
                }
            }
        }
        for (id, spent) in aside.spent {
            if let Some(group) = self.groups.get_mut(&id) {
                group.spent = group.spent.max(spent);
            }
        }
    }
}
