//! One table per Ready service, never per engine or retiring history book (032-213).
//! This holds observations, not authority. The driver must compare the original g,
//! durable turn, policy and accepted handoff at each observation and binding.
//! Keep the server pin. Sleep on the client. Never retry a lost reply.
#![cfg_attr(
    not(test),
    allow(dead_code, reason = "032-213: awaiting service dispatch")
)]

use crate::{
    receipts,
    socket::{Refusal, Settings},
};
use squeal_hooks::{Action, Hook, WaitId, stop};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[cfg(test)]
mod tests;

const MAX_WAITS: usize = 32;
const MAX_INPUT_BYTES: usize = 256 * 1024;
type Result<T> = std::result::Result<T, Refusal>;

/// Implement only on trusted, unfinished local state. Count all variable storage
/// (allocated capacities) besides the machine's asked names, with checked sums.
/// No receipt, reservation, engine, lease or client-supplied progress.
pub(super) trait Progress {
    fn retained(&self) -> Result<Retained<'_>>;
}

pub(super) struct Retained<'a> {
    pub slow: Option<&'a stop::Slow>,
    pub other_bytes: usize,
}

// Bound the retained literal fields together before copying. The native codec
// separately bounds escaping, framing and envelope bytes on the actual wire.
fn check_input(s: &Settings, hook: &Hook) -> Result<()> {
    s.check_size().map_err(|_| Refusal::TooLarge)?;
    let payload = hook.encode().map_err(|e| match e {
        squeal_hooks::Error::TooLarge => Refusal::TooLarge,
        squeal_hooks::Error::Invalid => Refusal::Invalid,
    })?;
    let paths = [&s.root, &s.home, &s.git, &s.node, &s.bundle];
    let mut sizes = paths
        .iter()
        .map(|p| p.as_os_str().len())
        .chain(s.env.iter().flat_map(|(k, v)| [k.len(), v.len()]))
        .chain([squeal_json::to_string(&payload).len()]);
    sizes
        .try_fold(MAX_INPUT_BYTES, usize::checked_sub)
        .ok_or(Refusal::TooLarge)?;
    Ok(())
}

struct Entry {
    settings: Settings,
    original: Hook,
    expiry: Instant,
}

struct Slot<P> {
    entry: Arc<Entry>,
    // Keep even the spent id until rotation, to reject a collision.
    id: Option<WaitId>,
    phase: Phase<P>,
}

enum Phase<P> {
    Parked(P),
    AwaitingFinish(Instant),
    CheckedOut,
    Won,
    Cancelled,
}

pub(super) struct Table<P> {
    slots: Arc<Mutex<Vec<Slot<P>>>>,
}

impl<P> Default for Table<P> {
    fn default() -> Self {
        Self {
            slots: Arc::new(Mutex::new(Vec::with_capacity(MAX_WAITS))),
        }
    }
}

/// Counts against capacity until parked or dropped, even on cancellation.
#[must_use]
pub(super) struct Checkout<P> {
    slots: Arc<Mutex<Vec<Slot<P>>>>,
    entry: Arc<Entry>,
    active: bool,
}

impl<P> Table<P> {
    /// Call before RecordWait/transfer or any other mutation. Inputs come from
    /// the bounded native decoder; expiry is the original absolute host end.
    pub(super) fn reserve(
        &self,
        settings: &Settings,
        hook: &Hook,
        expiry: Instant,
    ) -> Result<Checkout<P>> {
        if !matches!(hook.action, Action::Prepare(_))
            || expiry > Instant::now() + Duration::from_secs(3600)
        {
            return Err(Refusal::Invalid);
        }
        check_input(settings, hook)?;
        let entry = Arc::new(Entry {
            settings: settings.clone(),
            original: hook.clone(),
            expiry,
        });
        self.reap();
        let mut slots = self.slots.lock().unwrap();
        let now = Instant::now();
        if now >= expiry {
            return Err(Refusal::Conflict);
        }
        if slots.len() == MAX_WAITS {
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
                Phase::AwaitingFinish(by) => now >= by,
                Phase::Parked(_) => now >= s.entry.expiry,
                _ => false,
            })
            .collect::<Vec<_>>();
        drop(slots);
        drop(expired);
    }

    pub(super) fn poll(&self, settings: &Settings, hook: &Hook) -> Result<(Checkout<P>, P)> {
        let Action::Poll(id) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        let mut slots = self.slots.lock().unwrap();
        let index = locate(&slots, settings, hook, id)?;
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

    pub(super) fn cancel(&self, settings: &Settings, hook: &Hook) -> Result<()> {
        let Action::Cancel(id) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        let mut slots = self.slots.lock().unwrap();
        let index = locate(&slots, settings, hook, id)?;
        match slots[index].phase {
            Phase::Parked(_) => {
                let old = slots.swap_remove(index);
                drop(slots);
                drop(old);
            }
            Phase::CheckedOut => slots[index].phase = Phase::Cancelled,
            Phase::AwaitingFinish(_) | Phase::Won | Phase::Cancelled => {
                return Err(Refusal::Conflict);
            }
        }
        Ok(())
    }
}

fn locate<P>(slots: &[Slot<P>], settings: &Settings, hook: &Hook, id: &WaitId) -> Result<usize> {
    slots
        .iter()
        .position(|s| {
            let original = &s.entry.original;
            s.id.as_ref() == Some(id)
                && original.harness == hook.harness
                && original.session == hook.session
                && original.agent == hook.agent
                && &s.entry.settings == settings
                && Instant::now() < s.entry.expiry
        })
        .ok_or(Refusal::Conflict)
}

impl<P> Checkout<P> {
    pub(super) fn original(&self) -> &Hook {
        &self.entry.original
    }
    pub(super) fn expiry(&self) -> Instant {
        self.entry.expiry
    }

    fn slot<'a>(&self, slots: &'a mut [Slot<P>]) -> Result<&'a mut Slot<P>> {
        slots
            .iter_mut()
            .find(|s| Arc::ptr_eq(&s.entry, &self.entry) && Instant::now() < self.expiry())
            .ok_or(Refusal::Conflict)
    }

    /// A lost Finish cannot hold capacity until the one-hour event expiry.
    pub(super) fn await_finish(&mut self, by: Instant) -> Result<()> {
        let mut slots = self.slots.lock().unwrap();
        let slot = self.slot(&mut slots)?;
        if slot.id.is_some() || !matches!(slot.phase, Phase::CheckedOut) || by <= Instant::now() {
            return Err(Refusal::Conflict);
        }
        slot.phase = Phase::AwaitingFinish(by.min(self.expiry()));
        Ok(())
    }

    pub(super) fn finish(
        &mut self,
        table: &Table<P>,
        settings: &Settings,
        hook: &Hook,
    ) -> Result<Instant> {
        if !Arc::ptr_eq(&self.slots, &table.slots)
            || &self.entry.settings != settings
            || self.original() != hook
        {
            return Err(Refusal::Conflict);
        }
        let mut slots = self.slots.lock().unwrap();
        let slot = self.slot(&mut slots)?;
        let Phase::AwaitingFinish(by) = slot.phase else {
            return Err(Refusal::Conflict);
        };
        if Instant::now() >= by {
            return Err(Refusal::Conflict);
        }
        slot.phase = Phase::CheckedOut;
        Ok(by)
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

    pub(super) fn publish(mut self, id: WaitId, progress: P) -> Result<()>
    where
        P: Progress,
    {
        let retained = progress.retained()?;
        let left = stop::MAX_ASKED_BYTES
            .checked_sub(retained.other_bytes)
            .ok_or(Refusal::TooLarge)?;
        if retained
            .slow
            .is_some_and(|slow| !slow.fits(stop::MAX_ASKED_NAMES, left))
        {
            return Err(Refusal::TooLarge);
        }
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

impl<P> Drop for Checkout<P> {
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
