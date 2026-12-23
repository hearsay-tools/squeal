//! A routed dispatch's local entitlement, fixed at dispatch (032-361).

use super::{Allocation, Kind, Tier};
use crate::Work;

/// What a dispatch may hold here, fixed when it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entitlement {
    pub(super) run: crate::RunId,
    pub(super) kind: Kind,
    pub(super) held: Held,
    pub(super) want: usize,
    pub(super) least: usize,
    /// The host policy it was picked under (`Tier::pool`). A return asks
    /// the host's fast lane with this kind (TS `TierPermits.back`).
    pub(super) pool: crate::PoolAsk,
    queues: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Held {
    Lease(usize),
    Unleased(usize),
    Nothing,
}

impl Entitlement {
    /// `works` are the tier's selected files, for their local runner width
    /// (`widest` and `fewest`, `tiers.ts`), as `width.rs` asks for a tier.
    pub fn of(tier: &Tier, works: &[&Work]) -> Self {
        let files = tier.files.len().max(1);
        let width = |grant| works.iter().map(|w| w.width(grant)).max().unwrap_or(1);
        let (want, least) = if works.iter().any(|w| w.slot.is_some()) {
            (1, 1)
        } else {
            (width(files).min(files), width(1).min(files))
        };
        let (held, want, least) = match tier.allocation {
            Allocation::Local(n) => (Held::Lease(n), n, least.min(n)),
            Allocation::Unleased => (Held::Unleased(files), files, least),
            // An explicit group request runs without a grant here (its
            // direct start is Unleased), so its return does too.
            Allocation::Remote(_) if tier.pool.explicit => (Held::Nothing, files, least),
            Allocation::Remote(_) => (Held::Nothing, want, least),
        };
        // Its lane may have a local slot already: only the planner knows.
        let slot = matches!(tier.kind, Kind::Backlog | Kind::Turn)
            && works.iter().any(|w| w.slot.is_some());
        Self {
            queues: slot && matches!(tier.allocation, Allocation::Remote(_)),
            run: tier.id,
            kind: tier.kind,
            held,
            want,
            least,
            pool: tier.pool,
        }
    }
    /// The host policy a return asks under.
    pub fn pool(&self) -> crate::PoolAsk {
        self.pool
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    /// A background slot sent to the remote machine does not run here in the
    /// same dispatch: its files go back to the queue (`End::Returned`).
    pub fn queues(&self) -> bool {
        self.queues
    }
    /// False for an unleased start, which neither waits nor sizes a grant.
    pub fn leased(&self) -> bool {
        !matches!(self.held, Held::Unleased(_)) && !self.pool.explicit
    }
}
