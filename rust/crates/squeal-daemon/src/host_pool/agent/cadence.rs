//! Keeping marks fresh, the next deadline, and executing weights.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::{Agent, QUIET_MS, REFRESH_MS, Reg};

/// One resolved pool's executing workers: claimed leases' permits plus the
/// unleased workers its roots run. Unclaimed stages never count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Weight {
    pub dir: PathBuf,
    pub id: String,
    pub workers: usize,
}

impl Agent {
    /// The 10 s refresh while any pool ticks, and the 5 s rewrite of each
    /// served root's unchanged nonzero quiet count, on the monotonic clock.
    pub(super) fn keep_fresh(&mut self, now: u64) {
        let ticking = (self.pools.groups.values())
            .flat_map(|g| g.roots.values())
            .any(|r| r.pool.ticking());
        self.refresh_at = match self.refresh_at {
            _ if !ticking => None,
            None => Some(now.saturating_add(REFRESH_MS)),
            Some(at) if at <= now => {
                self.counts.refreshes += 1;
                let still = self.pools.refresh();
                still.then(|| now.saturating_add(REFRESH_MS))
            }
            keep => keep,
        };
        let due: Vec<_> = (self.served.values_mut())
            .filter(|s| s.quiet > 0 && s.quiet_at.saturating_add(QUIET_MS) <= now)
            .filter_map(|s| {
                s.quiet_at = now;
                s.inc().map(|inc| (inc, s.quiet))
            })
            .collect();
        for (inc, files) in due {
            self.counts.quiet_writes += 1;
            self.pools.expect_backlog(inc, files);
        }
    }

    /// The earliest of: a refused or pending demand's next look, a waiting
    /// registration, the refresh, a quiet rewrite, a demand's interest
    /// expiry on the bridge, or now when capacity grew during the looks.
    pub(super) fn next(&self, now: u64) -> Option<u64> {
        let mut next = self.exchange.next_expiry();
        let mut at = |t: u64| next = Some(next.map_or(t, |n| n.min(t)));
        if !self.prompted.is_empty() {
            at(now);
        }
        if let Some(t) = self.refresh_at {
            at(t);
        }
        for served in self.served.values() {
            match served.reg {
                Reg::Live(_) => {
                    let waits = served.unanswered.values().chain(served.refused.values());
                    waits.for_each(|w| at(w.due));
                    if served.quiet > 0 {
                        at(served.quiet_at.saturating_add(QUIET_MS));
                    }
                }
                Reg::Waiting { retry, .. } => at(retry),
                Reg::Unregistered => (),
            }
        }
        next
    }

    /// Executing workers per resolved pool, for the CPU split (032-375).
    /// A claim counts from the poll that reports it, before its turn
    /// settles: a turn that then launches nothing releases it a round later.
    pub fn weights(&self) -> Vec<Weight> {
        let mut by: BTreeMap<(PathBuf, String), usize> = BTreeMap::new();
        for t in self.tokens.values().filter(|t| t.claimed) {
            if let Some(held) = self.pools.leases.get(&t.lease) {
                let w = by.entry(held.key.clone()).or_default();
                *w = w.saturating_add(held.permits.len());
            }
        }
        for served in self.served.values().filter(|s| s.running > 0) {
            if let Some(key) = served.inc().and_then(|i| self.pools.incarnations.get(&i)) {
                let w = by.entry(key.clone()).or_default();
                *w = w.saturating_add(served.running);
            }
        }
        (by.into_iter())
            .map(|((dir, id), workers)| Weight { dir, id, workers })
            .collect()
    }
}
