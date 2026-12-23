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
    here: bool,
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
        let queues = matches!(tier.allocation, Allocation::Remote(_));
        Self {
            queues,
            here: !queues && !works.is_empty() && works.iter().all(|w| w.here),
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
    /// The planner counts it as remote, so it never runs here in the same
    /// dispatch: its files go back to the queue (`End::Returned`), and the
    /// planner's rules for this machine decide. An edit's tier is `Unleased`,
    /// which the planner counts here, so it does not wait.
    pub fn queues(&self) -> bool {
        self.queues
    }
    /// A tier of files that all came back so (`Work::here`).
    pub fn here(&self) -> bool {
        self.here
    }
    /// False for an unleased start, which neither waits nor sizes a grant.
    pub fn leased(&self) -> bool {
        !matches!(self.held, Held::Unleased(_)) && !self.pool.explicit
    }
}
