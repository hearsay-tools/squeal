//! A one-file background slot takes its lane's head. Refusing that head
//! removes the whole lane from consideration for this step. Keep just those
//! heads in the planner while a backlog drains, not a cached admission.
use super::*;
use std::ops::{Deref, DerefMut};

#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct Files {
    entries: BTreeMap<FileId, Entry>,
    order: Option<Order>,
}

/// While this exists there are no rests and **all** queued entries are
/// single-file background slots (no group, edit or second look). Those
/// facts survive the clock advancing; only the set of ready files can change.
struct Order {
    /// Best last. A start pops one id; a refusal leaves all lanes intact.
    lanes: BTreeMap<Lane, Vec<FileId>>,
    /// If false, no queued entry has Work::many, even among deferred files.
    many: bool,
    since: u64,
    until: Option<u64>,
}

impl Deref for Files {
    type Target = BTreeMap<FileId, Entry>;

    fn deref(&self) -> &Self::Target {
        &self.entries
    }
}

// No list of invalidation sites. Any mutable access drops the order, with
// two exceptions below: taking a head and settling an already taken file.
impl DerefMut for Files {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.order = None;
        &mut self.entries
    }
}

impl Files {
    pub fn starting(&mut self, id: &FileId) -> &mut Entry {
        let entry = self.entries.get_mut(id).unwrap();
        if let Some(order) = &mut self.order {
            let lane = &entry.work.lane;
            if order.lanes.get_mut(lane).and_then(Vec::pop) != Some(*id) {
                self.order = None;
            }
        }
        entry
    }

    pub fn finishing(&mut self, id: &FileId, run: RunId, accepted: bool) -> Option<&mut Entry> {
        let entry = self.entries.get_mut(id)?;
        if !accepted || entry.phase != Phase::Running(run) {
            self.order = None;
        }
        Some(entry)
    }

    pub fn indexed(&self) -> bool {
        self.order.is_some()
    }

    pub fn no_many(&self) -> bool {
        self.order.as_ref().is_some_and(|o| !o.many)
    }

    fn current(&self, now: u64) -> bool {
        self.order
            .as_ref()
            .is_some_and(|o| now >= o.since && o.until.is_none_or(|at| now < at))
    }

    pub fn heads(&self, now: u64) -> Option<impl Iterator<Item = &Entry>> {
        let lanes = self
            .order
            .as_ref()
            .filter(|_| self.current(now))?
            .lanes
            .values();
        Some(lanes.filter_map(|v| v.last()).map(|id| &self.entries[id]))
    }
}

impl Scheduler {
    pub(super) fn prepare_slots(&mut self, now: u64) {
        if !self.quiet.is_empty() {
            self.files.order = None;
            return;
        }
        if !self.files.current(now) {
            self.files.order = self.slot_order(now);
        }
    }

    pub(super) fn deferred_slot(&self) -> Option<u64> {
        self.files.order.as_ref()?.until
    }

    fn slot_order(&self, now: u64) -> Option<Order> {
        let mut until = queue::Wake::default();
        let mut due = Vec::new();
        let mut many = false;
        for entry in self.files.values() {
            if entry.rest.is_some() {
                return None;
            }
            if entry.phase != Phase::Queued {
                continue;
            }
            if entry.work.group.is_some()
                || entry.work.slot != Some(1)
                || entry.first()
                || entry.looks()
            {
                return None;
            }
            many |= entry.work.many;
            if entry.ready_at > now {
                until.at(entry.ready_at);
            } else {
                due.push(entry);
            }
        }
        // Busy::holds must be lane-wide: a rekey still held by an old run
        // could hide a runnable file behind it. Include runs set aside too.
        for flight in self.flights.values().chain(self.waiting.values()) {
            if flight
                .selected
                .keys()
                .any(|id| self.files.get(id).is_some_and(|e| e.phase == Phase::Queued))
            {
                return None;
            }
        }
        due.sort_unstable_by_key(|e| e.order());
        // Taking back files from another scheduler can duplicate even seq.
        // An unstable sort of lane heads need not break that tie as the
        // full queue does (and a busy lane can change the sort's input).
        if due
            .windows(2)
            .any(|pair| pair[0].order() == pair[1].order())
        {
            return None;
        }
        let mut lanes = BTreeMap::<_, Vec<_>>::new();
        for entry in due.into_iter().rev() {
            lanes
                .entry(entry.work.lane)
                .or_default()
                .push(entry.work.id);
        }
        Some(Order {
            lanes,
            many,
            since: now,
            until: until.0,
        })
    }
}
