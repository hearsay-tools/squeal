//! Ready observations follow the service, not a retiring history book (032-213).
//! First Stop grace uses the same protocol in a separate table per engine.
//! This holds observations, not authority. The driver must compare the original g,
//! durable turn, policy and accepted handoff at each observation and binding.
//! Keep the server pin. Sleep on the client. Never retry a lost reply.

use super::inputs::WaitInputs;
pub(super) use super::inputs::{Progress, Retained};
use crate::{
    receipts,
    socket::{Refusal, Settings},
};
use squeal_hooks::{Action, Hook, WaitId};
use std::{
    sync::{Arc, Mutex},
    time::Instant,
};
#[cfg(test)]
use {squeal_hooks::stop, std::time::Duration};

#[cfg(test)]
mod tests;

const MAX_WAITS: usize = 32;
type Result<T> = std::result::Result<T, Refusal>;

// The engine already fixes the server, root and settings. The lifecycle epoch
// of the session rejects even an intervening open followed by an end (ABA).
#[derive(PartialEq)]
pub(super) struct First {
    pub key: crate::consumers::Key,
    pub harness: squeal_hooks::Harness,
    pub epoch: u64,
}

struct Entry<K> {
    key: K,
    expiry: Instant,
}

struct Slot<P, K> {
    entry: Arc<Entry<K>>,
    // Keep even the spent id until rotation, to reject a collision.
    id: Option<WaitId>,
    phase: Phase<P>,
}

enum Phase<P> {
    Parked(P),
    CheckedOut,
    Won,
    Cancelled,
}

pub(super) struct Table<P, K = WaitInputs> {
    slots: Arc<Mutex<Vec<Slot<P, K>>>>,
}

impl<P, K> Default for Table<P, K> {
    fn default() -> Self {
        Self {
            slots: Arc::new(Mutex::new(Vec::with_capacity(MAX_WAITS))),
        }
    }
}

/// Native observations remain charged through cancellation. First Stop
/// has no resources to drain and can release its slot immediately.
#[must_use]
pub(super) struct Checkout<P, K = WaitInputs> {
    slots: Arc<Mutex<Vec<Slot<P, K>>>>,
    entry: Arc<Entry<K>>,
    active: bool,
}

impl<P> Table<P> {
    /// Call before RecordWait or any other mutation. Inputs come from
    /// the bounded native decoder; expiry is the original absolute host end.
    pub(super) fn reserve(
        &self,
        settings: &Settings,
        hook: &Hook,
        expiry: Instant,
    ) -> Result<Checkout<P>> {
        let inputs = WaitInputs::new(settings, hook, expiry)?;
        self.reap();
        self.insert(inputs, expiry, |_, _| false)
    }

    pub(super) fn poll(&self, settings: &Settings, hook: &Hook) -> Result<(Checkout<P>, P)> {
        let Action::Poll(id) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        self.poll_if(id, |input| input.matches(settings, hook))
    }

    pub(super) fn cancel(&self, settings: &Settings, hook: &Hook) -> Result<()> {
        let Action::Cancel(id) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        self.cancel_if(id, |input| input.matches(settings, hook), true)
    }
}

impl<P> Table<P, First> {
    pub(super) fn waiting(&self) -> bool {
        let now = Instant::now();
        self.slots.lock().unwrap().iter().any(|s| {
            s.entry.expiry > now && matches!(s.phase, Phase::Parked(_) | Phase::CheckedOut)
        })
    }
    pub(super) fn reserve_first(
        &self,
        first: First,
        expiry: Instant,
    ) -> Result<Checkout<P, First>> {
        let now = Instant::now();
        let current = |old: &First| {
            old.epoch >= first.epoch
                || old.key.identity().session_id != first.key.identity().session_id
        };
        self.slots
            .lock()
            .unwrap()
            .retain(|slot| slot.entry.expiry > now && current(&slot.entry.key));
        self.insert(first, expiry, |a, b| a.key == b.key)
    }

    pub(super) fn poll_first(&self, first: &First, id: &WaitId) -> Result<(Checkout<P, First>, P)> {
        self.poll_if(id, |key| key == first)
    }

    pub(super) fn cancel_first(&self, first: &First, id: &WaitId) -> Result<()> {
        self.cancel_if(id, |key| key == first, false)
    }
}

impl<P, K> Table<P, K> {
    fn insert(
        &self,
        key: K,
        expiry: Instant,
        duplicate: impl Fn(&K, &K) -> bool,
    ) -> Result<Checkout<P, K>> {
        let entry = Arc::new(Entry { key, expiry });
        let mut slots = self.slots.lock().unwrap();
        let now = Instant::now();
        if now >= expiry {
            return Err(Refusal::Conflict);
        }
        if slots.len() == MAX_WAITS || slots.iter().any(|s| duplicate(&s.entry.key, &entry.key)) {
            return Err(Refusal::Busy);
        }
        slots.push(Slot {
            entry: entry.clone(),
            id: None,
            phase: Phase::CheckedOut,
        });
        Ok(Checkout {
            slots: self.slots.clone(),
            entry,
            active: true,
        })
    }

    /// Optional on a service tick, automatic at admission. Checked-out work
    /// remains charged until Drop and cannot win or park after expiry.
    pub(super) fn reap(&self) {
        let mut slots = self.slots.lock().unwrap();
        let now = Instant::now();
        let expired = slots
            .extract_if(.., |s| match s.phase {
                Phase::Parked(_) => now >= s.entry.expiry,
                _ => false,
            })
            .collect::<Vec<_>>();
        drop(slots);
        drop(expired);
    }

    fn poll_if(&self, id: &WaitId, matches: impl Fn(&K) -> bool) -> Result<(Checkout<P, K>, P)> {
        let mut slots = self.slots.lock().unwrap();
        let index = locate(&slots, id, matches)?;
        let slot = &mut slots[index];
        if !matches!(slot.phase, Phase::Parked(_)) {
            return Err(Refusal::Conflict);
        }
        let Phase::Parked(progress) = std::mem::replace(&mut slot.phase, Phase::CheckedOut) else {
            unreachable!()
        };
        Ok((
            Checkout {
                slots: self.slots.clone(),
                entry: slot.entry.clone(),
                active: true,
            },
            progress,
        ))
    }

    fn cancel_if(
        &self,
        id: &WaitId,
        matches: impl Fn(&K) -> bool,
        keep_charge: bool,
    ) -> Result<()> {
        let mut slots = self.slots.lock().unwrap();
        let index = locate(&slots, id, matches)?;
        match slots[index].phase {
            Phase::CheckedOut if keep_charge => slots[index].phase = Phase::Cancelled,
            Phase::Parked(_) | Phase::CheckedOut => {
                let old = slots.swap_remove(index);
                drop(slots);
                drop(old);
            }
            Phase::Won | Phase::Cancelled => {
                return Err(Refusal::Conflict);
            }
        }
        Ok(())
    }
}

fn locate<P, K>(slots: &[Slot<P, K>], id: &WaitId, matches: impl Fn(&K) -> bool) -> Result<usize> {
    slots
        .iter()
        .position(|s| {
            s.id.as_ref() == Some(id) && matches(&s.entry.key) && {
                let now = Instant::now();
                #[cfg(test)]
                let now = super::faults::peer_clock::lookup(s.entry.expiry, now);
                now < s.entry.expiry
            }
        })
        .ok_or(Refusal::Conflict)
}

impl<P> Checkout<P> {
    pub(super) fn original(&self) -> &Hook {
        &self.entry.key.original
    }
}

impl<P, K> Checkout<P, K> {
    pub(super) fn expiry(&self) -> Instant {
        self.entry.expiry
    }

    fn slot<'a>(&self, slots: &'a mut [Slot<P, K>]) -> Result<&'a mut Slot<P, K>> {
        slots
            .iter_mut()
            .find(|s| Arc::ptr_eq(&s.entry, &self.entry) && Instant::now() < self.expiry())
            .ok_or(Refusal::Conflict)
    }

    /// Synchronously spend the current token before a reservation or effect.
    /// For Trim, keep this checkout and park only after a confirmed commit.
    pub(super) fn win(&mut self) -> Result<()> {
        let mut slots = self.slots.lock().unwrap();
        let slot = self.slot(&mut slots)?;
        if !matches!(slot.phase, Phase::CheckedOut) {
            return Err(Refusal::Conflict);
        }
        slot.phase = Phase::Won;
        Ok(())
    }

    /// Win and release capacity before passing the original event into 127.
    /// Never return to this table after that handoff, even on failure.
    pub(super) fn spend(mut self) -> Result<()> {
        self.win()
    }

    /// No intervening effect, or a *confirmed* intermediate one. Recheck
    /// cancellation and expiry after validation and entropy, under the gate.
    #[cfg(test)]
    pub(super) fn park(self, progress: P) -> Result<WaitId>
    where
        P: Progress,
    {
        let id = self.next_id()?;
        self.publish(id.clone(), progress)?;
        Ok(id)
    }

    // Encode the candidate under the owner, publish only after its final check.
    pub(super) fn next_id(&self) -> Result<WaitId> {
        receipts::token('w')
            .map(WaitId)
            .map_err(|_| Refusal::Unavailable)
    }

    pub(super) fn publish(self, id: WaitId, progress: P) -> Result<()>
    where
        P: Progress,
    {
        progress.retained()?.check()?;
        self.rotate(id, progress)
    }

    fn rotate(mut self, id: WaitId, progress: P) -> Result<()> {
        let mut slots = self.slots.lock().unwrap();
        if slots.iter().any(|s| s.id.as_ref() == Some(&id)) {
            return Err(Refusal::Conflict);
        }
        let slot = self.slot(&mut slots)?;
        if !matches!(slot.phase, Phase::CheckedOut | Phase::Won) {
            return Err(Refusal::Conflict);
        }
        slot.id = Some(id);
        slot.phase = Phase::Parked(progress);
        self.active = false;
        Ok(())
    }
}

impl<P, K> Drop for Checkout<P, K> {
    fn drop(&mut self) {
        if self.active {
            let mut slots = self.slots.lock().unwrap();
            if let Some(i) = slots
                .iter()
                .position(|s| Arc::ptr_eq(&s.entry, &self.entry))
            {
                let old = slots.swap_remove(i);
                drop(slots);
                drop(old);
            }
        }
    }
}

impl<P> Checkout<P, First> {
    // First Stop retains only the original bounded entry and fast machine.
    pub(super) fn publish_first(self, id: WaitId, progress: P) -> Result<()> {
        self.rotate(id, progress)
    }
}
