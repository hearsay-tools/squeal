//! The bridge while no agent answers, and its restart for a new one (032-556).

use super::{Bridge, RootState, Stage, host};
use std::sync::Arc;

impl Bridge {
    /// Ends every demand and unclaimed stage. Claims and leases stay: their
    /// tiers run, and the gone agent still holds the permits.
    pub(in crate::capacity) fn lose(&mut self, why: Arc<str>) {
        for root in self.roots.values_mut() {
            root.wanted.clear();
            root.withdrawn.clear();
            root.holds.retain(|h| h.stage != Stage::Staged);
        }
        self.lost = Some(why);
    }

    pub(in crate::capacity) fn held(&self) -> bool {
        (self.roots.values()).any(|r| r.holds.iter().any(|h| h.stage != Stage::Staged))
    }

    /// Forgets what the last agent was told. `lost` stays until the new
    /// agent's first poll, so nothing waits for one that never starts.
    pub(in crate::capacity) fn renew(&mut self) {
        self.roots.retain(|_, r| !r.retired);
        for root in self.roots.values_mut() {
            *root = RootState {
                limits: root.limits,
                analysis: root.analysis,
                quiet: root.quiet,
                ..RootState::default()
            };
        }
        self.wake();
    }

    pub(in crate::capacity) fn trouble(&self, owner: u64) -> Option<Arc<str>> {
        let own = || self.roots.get(&owner)?.trouble.clone();
        self.lost.clone().or_else(own)
    }

    /// What the host's last look read, if it refused this planner.
    pub(in crate::capacity) fn gate(&self, owner: u64) -> Option<host::Gate> {
        let root = self.roots.get(&owner)?;
        self.refused(owner, 0).then_some(root.gate).flatten()
    }
}
