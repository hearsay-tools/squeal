//! Registration of a root with the driver, and its retries.

use squeal_presence::host::pool::{PoolDir, PoolError};
use squeal_presence::host::slow_slot_dir;
use squeal_scheduler::capacity::host::{Config, Pool, backlog_share_slots};
use squeal_scheduler::capacity::{Limits, Root};

use super::{Agent, RECHECK_MS, Reg, Standing, Worktree};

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
    /// dropped and nothing is kept. A second call for a served root keeps
    /// the live registration.
    pub fn register(&mut self, root: Root, worktree: Worktree) -> Option<Standing> {
        if !self.exchange.limits(root, limits_of(&worktree.config)) {
            return None;
        }
        if let Some(served) = self.served.get(&root)
            && served.inc().is_some()
        {
            return Some(Standing::Served);
        }
        let now = (self.mono)();
        Some(self.attempt(root, worktree, now))
    }

    /// Registers again each waiting root that is due.
    pub(super) fn retry(&mut self, now: u64) {
        let due: Vec<Root> = (self.served.iter())
            .filter(|(_, s)| matches!(s.reg, Reg::Waiting { retry, .. } if retry <= now))
            .map(|(r, _)| *r)
            .collect();
        for root in due {
            let served = self.served.get_mut(&root).expect("listed above");
            let Reg::Waiting { worktree, .. } =
                std::mem::replace(&mut served.reg, Reg::Unregistered)
            else {
                continue;
            };
            self.attempt(root, *worktree, now);
        }
    }

    /// Checks the directory and a live conflict before the driver takes the
    /// worktree, so a refused attempt keeps its CPU sources for the retry.
    fn attempt(&mut self, root: Root, worktree: Worktree, now: u64) -> Standing {
        self.counts.registrations += 1;
        let uid = self.pools.uid;
        let spelled = slow_slot_dir(&worktree.env, uid);
        let refused = match PoolDir::prepare(&spelled, uid) {
            Err(PoolError::Refused(why)) => Some(Standing::Closed(why)),
            Err(e) => Some(Standing::Failed(e.to_string())),
            Ok(dir) => {
                let live = (self.pools.groups.get(dir.path()))
                    .and_then(|g| g.roots.get(&worktree.config.id));
                let normal = super::super::normal(worktree.config.clone());
                live.is_some_and(|r| *r.pool.config() != normal)
                    .then_some(Standing::Conflict)
            }
        };
        let served = self.served_mut(root);
        if let Some(standing) = refused {
            served.reg = Reg::Waiting {
                worktree: Box::new(worktree),
                retry: now.saturating_add(RECHECK_MS),
            };
            served.standing = standing.clone();
            for wait in served.unanswered.values_mut() {
                wait.due = now.saturating_add(RECHECK_MS);
            }
            return standing;
        }
        let standing = match self.pools.register(worktree) {
            Ok(inc) => {
                let served = self.served.get_mut(&root).expect("served above");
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
                    self.served.get_mut(&root).expect("served above").quiet_at = now;
                }
                Standing::Served
            }
            // The directory changed between the check and the driver's own:
            // the worktree is spent, so the daemon must register it again.
            Err(f) => Standing::Closed(format!("{f:?}")),
        };
        self.served.get_mut(&root).expect("served above").standing = standing.clone();
        standing
    }
}
