//! Registration of a root with the driver, and its retries.

use squeal_scheduler::capacity::host::{Config, Pool, backlog_share_slots};
use squeal_scheduler::capacity::{Limits, Root};

use super::super::Failed;
use super::super::cpu::Share;
use super::{Agent, Incarnation, RECHECK_MS, Reg, Standing, Worktree};

/// A root's permanent widths from its settings: `Pool::most()`, and the
/// backlog budget denominator (background share slots under the project cap).
pub fn limits_of(config: &Config) -> Limits {
    let pool = Pool::new(config.clone(), None, None, 0);
    let most = pool.most();
    let budget = backlog_share_slots(pool.ceiling(), pool.config().host_slots, 1).min(most);
    Limits { most, budget }
}

impl Agent {
    /// Serves `root` (an `Admission::root()`) with its worktree's resolved
    /// environment and settings. The bridge learns the root's limits first,
    /// so its retirement reaches this agent exactly once even when the
    /// driver could not register it. `None`: the `Admission` already
    /// dropped and nothing is kept. A second call for a root already
    /// registered (served or waiting to register again) changes nothing:
    /// not its settings, limits, retry or standing; it answers the standing.
    /// With a CPU split the agent gives the worktree its readers, replacing
    /// any it carried; a refused worktree keeps them for its retries.
    pub fn register(&mut self, root: Root, mut worktree: Worktree) -> Option<Standing> {
        if let Some(served) = self.served.get(&root)
            && !matches!(served.reg, Reg::Unregistered)
        {
            return Some(served.standing.clone());
        }
        if !self.exchange.limits(root, limits_of(&worktree.config)) {
            return None;
        }
        let share = (self.cpu.as_mut()).map(|cpu| cpu.supply(&mut worktree));
        let now = (self.mono)();
        let standing = self.attempt(root, worktree, share, now);
        self.reweigh();
        Some(standing)
    }

    /// Registers again each waiting root that is due.
    pub(super) fn retry(&mut self, now: u64) {
        let due: Vec<Root> = (self.served.iter())
            .filter(|(_, s)| matches!(s.reg, Reg::Waiting { retry, .. } if retry <= now))
            .map(|(r, _)| *r)
            .collect();
        for root in due {
            let served = self.served.get_mut(&root).expect("listed above");
            let Reg::Waiting {
                worktree, share, ..
            } = std::mem::replace(&mut served.reg, Reg::Unregistered)
            else {
                continue;
            };
            self.attempt(root, *worktree, share, now);
        }
    }

    /// One driver registration. A refused worktree comes back with its CPU
    /// sources and waits `RECHECK_MS` to register again.
    fn attempt(
        &mut self,
        root: Root,
        worktree: Worktree,
        share: Option<Share>,
        now: u64,
    ) -> Standing {
        self.counts.registrations += 1;
        let (worktree, failed) = match self.pools.enter(worktree) {
            Ok(inc) => {
                // Serving activates the pool and reads (known unleased work
                // now, pending demands in this round's looks). No round
                // samples while no pool is served, so after a refused
                // registration's long wait the last sample may be minutes
                // old: read the source first (within the split's gap, not
                // at all), so no first read starts from before the gap.
                if let Some(cpu) = self.cpu.as_mut() {
                    cpu.split.sample();
                }
                let key = self.pools.incarnations.get(&inc).cloned();
                if let (Some(cpu), Some(key), Some(share)) = (self.cpu.as_mut(), key, share) {
                    cpu.adopt(key, share);
                }
                self.serve(root, inc, now);
                return Standing::Served;
            }
            Err(refused) => refused,
        };
        let standing = match failed {
            Failed::Mismatch { .. } => Standing::Conflict,
            other => Standing::Failed(other.to_string()),
        };
        if let Standing::Failed(why) = &standing {
            self.exchange.report(root, None, Some(why.clone()));
        }
        let served = self.served_mut(root);
        let retry = now.saturating_add(RECHECK_MS);
        served.reg = Reg::Waiting {
            worktree,
            share,
            retry,
        };
        served.standing = standing.clone();
        for wait in served.unanswered.values_mut() {
            wait.due = retry;
        }
        standing
    }

    /// The root is registered: its pending demands look now and its
    /// unleased workers and quiet count are stated.
    fn serve(&mut self, root: Root, inc: Incarnation, now: u64) {
        self.exchange.report(root, None, None);
        let served = self.served_mut(root);
        served.reg = Reg::Live(inc);
        served.standing = Standing::Served;
        for wait in served.unanswered.values_mut() {
            wait.due = 0;
        }
        let quiet = served.quiet;
        self.restate_running(root);
        if quiet > 0 {
            self.counts.quiet_writes += 1;
            self.pools.expect_backlog(inc, quiet);
            self.served_mut(root).quiet_at = now;
        }
    }
}
