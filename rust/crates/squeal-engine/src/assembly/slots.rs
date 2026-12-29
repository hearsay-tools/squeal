//! 032-1127. A flight owns the permits, not the queue entry or the grant.
//! No host files or SQLite in the engine. A synthetic quiet plan takes none.
use super::*;
use squeal_scheduler::{Ask, Grant, Step};

/// The host's non-blocking attempt, one permit per file in order. A failure
/// must not let a run through. Publish why, just as on a busy slot.
pub enum GroupSlot {
    Taken(Vec<Box<dyn Send>>),
    Waiting {
        activity: Value,
        problem: Option<String>,
    },
}

type Take = dyn FnMut(&str, usize, &[TestFileRef]) -> GroupSlot + Send;

#[derive(Default)]
pub(super) struct Slots {
    take: Option<Box<Take>>,
    pub waits: BTreeMap<u32, (Value, Option<String>)>,
    pub held: Vec<Box<dyn Send>>,
    refusals: u64,
}

impl WorktreeEngine {
    /// A hosted registration supplies its own user settings and clone.
    pub fn group_slots(
        &mut self,
        take: impl FnMut(&str, usize, &[TestFileRef]) -> GroupSlot + Send + 'static,
    ) {
        self.slots.take = Some(Box::new(take));
    }

    pub fn slot_waits(&self) -> impl Iterator<Item = (String, &Value, Option<&str>)> {
        self.slots
            .waits
            .iter()
            .filter_map(|(&id, (activity, problem))| {
                if !self.scheduler.waits_for_slot(id) {
                    return None;
                }
                let group = self.config.facts.groups().get(id as usize)?;
                Some((group.name.to_string(), activity, problem.as_deref()))
            })
    }

    /// Read the queue on a new refusal, not on every owner turn.
    pub fn slot_refusals(&self) -> u64 {
        self.slots.refusals
    }

    /// First attempts need not have an inherited `queued` mark in the store.
    /// A second look, as in `unfinished`, leaves its first result standing.
    pub fn slot_queue(&self) -> impl Iterator<Item = (TestFileRef, &str)> {
        self.scheduler.queued().filter_map(|w| {
            if w.second
                || !self.scheduler.waits_for_slot(w.group?)
                || !self.inventory.contains(w.id)
            {
                return None;
            }
            Some((self.inventory.file(&self.ledger, w.id), w.key.as_str()))
        })
    }

    pub(super) fn plan_with_slots(&mut self, grant: impl FnMut(Ask) -> Option<Grant>) -> Step {
        let slots = &mut self.slots;
        let Some(take) = &mut slots.take else {
            return self.scheduler.step(self.now, grant);
        };
        self.scheduler
            .step_with_slots(self.now, grant, |id, cap, files| {
                let index = id as usize;
                if self.config.limits(index).get("maxParallel").is_none() {
                    return files.len();
                }
                let group = &self.config.facts.groups()[index];
                let names: Vec<_> = files
                    .iter()
                    .map(|&f| self.inventory.file(&self.ledger, f))
                    .collect();
                match take(&group.name.to_string(), cap, &names) {
                    GroupSlot::Taken(held) => {
                        slots.waits.remove(&id);
                        slots.held = held;
                        slots.held.len()
                    }
                    GroupSlot::Waiting { activity, problem } => {
                        slots.refusals += 1;
                        slots.waits.insert(id, (activity, problem));
                        0
                    }
                }
            })
    }
}
