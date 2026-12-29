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
    /// Somebody asked for a run of it, and it has not started.
    pub fn asked(&self, id: FileId) -> bool {
        let asked = |e: &Entry| e.work.forced && e.phase == Phase::Queued;
        self.files.get(&id).is_some_and(asked)
    }
    /// Work that still has to run, or that rests.
    pub fn owed(&self) -> impl Iterator<Item = &Work> {
        let owed = |e: &&Entry| e.phase == Phase::Queued || e.rest.is_some();
        self.files.values().filter(owed).map(|e| &e.work)
    }
}

impl Scheduler {
    /// This run has ended, and only the listing after `take_back` can judge it.
    /// It holds no lane until then. Call it before `set_aside`: its files stay
    /// with it, but for those that the first part runs anew.
    pub fn wait_aside(&mut self, run: RunId) {
        self.waiting.extend(self.flights.remove_entry(&run));
    }

    /// Only these files may run until `take_back`. The others keep their place,
    /// their wait and their rest there. An open run of one of them counts for
    /// nothing here, so the file waits for its next run, as it waited for this.
    pub fn set_aside(&mut self, stays: impl Fn(FileId) -> bool) -> Aside {
        let (mut aside, files) = std::mem::take(&mut *self.files)
            .into_iter()
            .partition::<BTreeMap<_, _>, _>(|(id, _)| !stays(*id));
        for entry in aside.values_mut() {
            if matches!(entry.phase, Phase::Running(run) if !self.waiting.contains_key(&run)) {
                entry.phase = Phase::Queued;
            }
        }
        *self.files = files;
        for entry in self.files.values_mut() {
            if matches!(entry.phase, Phase::Running(run) if self.waiting.contains_key(&run)) {
                entry.phase = Phase::Queued;
            }
        }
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

    /// What was decided for a file meanwhile stays. If that has no result yet,
    /// it is still the work of the edit that waited here (032-760).
    pub fn take_back(&mut self, aside: Aside) {
        self.flights.append(&mut self.waiting);
        for (id, mut old) in aside.files {
            // Its run was lost or given up meanwhile.
            if matches!(old.phase, Phase::Running(run) if !self.flights.contains_key(&run)) {
                old.phase = Phase::Queued;
            }
            let wait = aside.waits.get(&id);
            match self.files.entry(id) {
                btree_map::Entry::Vacant(e) => {
                    e.insert(old);
                }
                btree_map::Entry::Occupied(mut e) => {
                    let new = e.get_mut();
                    if new.phase == Phase::Settled || old.phase == Phase::Settled {
                        continue;
                    }
                    new.origin = new.origin.min(old.origin);
                    new.keep(&old, new.by_edit);
                }
            }
            if let Some(wait) = wait {
                self.waits.entry(id).or_insert(*wait);
            }
        }
        for (id, spent) in aside.spent {
            if let Some(group) = self.groups.get_mut(&id) {
                group.spent = group.spent.max(spent);
            }
        }
    }
}
