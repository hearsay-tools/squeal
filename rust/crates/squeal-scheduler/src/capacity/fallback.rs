//! A clone without the shared pool (032-556): the pool's files cannot be used,
//! or the agent's thread is gone. Its worktrees then keep to `hostSlots` and
//! the background ceiling together, on this clone's own count. Other clones
//! are not seen, so two such clones can exceed the ceiling (stable too).

use super::{Capacity, Exchange, State, host};

impl State {
    /// The workers left of `cap` on this clone's own count. `least` raises
    /// the cap, so a runner that needs more workers still gets its turn.
    pub(super) fn alone(&self, cap: usize, least: usize) -> usize {
        let used = self.usage();
        cap.max(least)
            .saturating_sub(used.local + used.reserved)
            .saturating_sub(used.unleased)
    }

    /// What status says of a wait for this clone's own count.
    pub(super) fn own_gate(&self, limit: usize, cap: usize) -> host::Gate {
        let used = self.usage();
        host::Gate {
            busy_cores: None,
            cpus: limit,
            host_slots: cap,
            grants: used.local + used.reserved,
        }
    }
}

impl Capacity {
    /// The agent is gone. Until [`Self::host_again`]'s exchange polls, every
    /// ask runs on the clone's own count and `why` is each root's trouble.
    /// Permits of running tiers stay recorded: see [`Self::host_held`].
    pub fn host_lost(&self, why: &str) {
        let mut state = self.state.lock().unwrap();
        if let Some(b) = &mut state.bridge {
            b.lose(why.into());
        }
    }

    /// Whether a running tier or lint part still holds the agent's permits.
    /// The agent may be dropped only when none does.
    pub fn host_held(&self) -> bool {
        let state = self.state.lock().unwrap();
        state
            .bridge
            .as_ref()
            .is_some_and(super::bridge::Bridge::held)
    }

    /// An exchange for a new agent, after [`Self::host_lost`] and once
    /// nothing is held. The agent must register each live root again.
    pub fn host_again(&self) -> Exchange {
        let mut state = self.state.lock().unwrap();
        if let Some(b) = &mut state.bridge {
            b.renew();
        }
        Exchange::new(self.state.clone(), self.signal.clone())
    }
}
