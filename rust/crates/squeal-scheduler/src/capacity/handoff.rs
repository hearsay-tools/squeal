use super::*;

/// The runner may give a local grant back and later fall back to local execution.
/// A token ends at terminal ack, not when the remote call returns.
#[derive(Clone)]
pub struct Handoff {
    pool: Capacity,
    owner: u64,
}
pub struct Permit {
    handoff: Handoff,
    generation: u64,
}

impl Admission {
    pub fn handoff(&self) -> Handoff {
        Handoff {
            pool: self.pool.clone(),
            owner: self.owner,
        }
    }
}
impl Handoff {
    pub fn flight(&self) -> Permit {
        let mut state = self.pool.state.lock().unwrap();
        state.sequence = state.sequence.checked_add(1).expect("capacity generation");
        let generation = state.sequence;
        if state.slots.contains_key(&self.owner) {
            state.transfers.insert(self.owner, (generation, false));
        }
        Permit {
            handoff: self.clone(),
            generation,
        }
    }
}
impl Permit {
    pub fn away(&self) {
        self.move_to(0);
    }
    /// Some(0) means wait for a slot. None means this dispatch retired.
    pub fn back(&self, want: usize) -> Option<usize> {
        self.move_to(want.max(1))
    }
    fn move_to(&self, want: usize) -> Option<usize> {
        let Handoff { pool, owner } = &self.handoff;
        let mut state = pool.state.lock().unwrap();
        let (generation, changed) = state.transfers.get_mut(owner)?;
        if *generation != self.generation {
            return None;
        }
        *changed = true;
        let before = std::mem::take(state.slots.get_mut(owner)?);
        let mut next = Usage::default();
        let width = if want == 0 {
            0
        } else if before.unleased > 0 {
            next.unleased = before.unleased;
            want.min(before.unleased)
        } else {
            let used = state.usage();
            next.local =
                want.min((pool.limit - used.local - used.reserved).saturating_sub(used.unleased));
            next.local
        };
        state.slots.insert(*owner, next);
        Some(width)
    }
}

impl Handoff {
    /// A concurrent edit costs unleased width without taking over the
    /// batch's transfer generation. The next finish reconciles either ack.
    pub fn beside(&self, edit: &Tier) {
        let mut state = self.pool.state.lock().unwrap();
        if state.slots.contains_key(&self.owner) {
            state.beside.insert(self.owner, (edit.id, edit.files.len()));
        }
    }

    pub fn acknowledged(&self, id: super::super::RunId) {
        let mut state = self.pool.state.lock().unwrap();
        if let Some((edit, _)) = state.beside.remove(&self.owner)
            && edit != id
        {
            // Batch acked first. The surviving edit becomes the primary
            // unleased tier; a late fallback cannot reclaim its slot.
            state.transfers.remove(&self.owner);
        }
    }
}
