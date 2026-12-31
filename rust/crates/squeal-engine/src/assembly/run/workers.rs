//! How many test processes a run is told it may have (032-1310).
use super::*;

impl WorktreeEngine {
    /// Only a grant says how many. An edit's run has none, so its runner takes
    /// its own default: for Vitest one less than the machine has CPUs. One for
    /// each file is one more on a machine with four, and every other worktree's
    /// tests then wait for a CPU (032-1303).
    ///
    /// A group run that somebody asked for has no grant either. Its Vitest gets
    /// the group's own limits, as `laneInstanceWorkers` in TypeScript. And a
    /// second fast tier, beside a batch, has the size of a tier (`besideVitest`).
    pub(super) fn workers(&self, tier: &Tier, part: usize) -> io::Result<Option<i64>> {
        if tier.pool.explicit {
            if !self.config.hosts[part].at().separate_pass() {
                return Ok(None);
            }
            let limits = self.config.limits(self.inventory.owner(tier.files[0]));
            let of = |name: &str| limits[name].as_i64();
            return Ok(of("maxWorkers").max(of("maxParallel")));
        }
        match tier.allocation {
            Allocation::Local(n) | Allocation::Remote(Some(n)) => {
                Some(i64::try_from(n).map_err(io::Error::other)).transpose()
            }
            _ if self.scheduler.is_beside(tier.id) => Ok(self.config.policy["tierSize"].as_i64()),
            Allocation::Unleased | Allocation::Remote(None) => Ok(None),
        }
    }
}
