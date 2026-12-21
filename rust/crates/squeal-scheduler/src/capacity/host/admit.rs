//! The CPU gate, the floor and the refusal log of one look (TS
//! `LockFilePool#gated`, `#served`, `#logRefusal`, 0.1.812).

use super::gate::{
    Background, background_of, ceiling_refusal_line, gated_cores, gated_permits, refusal_of,
    served_before,
};
use super::look::Plan;
use super::pool::Pool;
use super::{Ask, Gate, Kind, Mark};

impl Pool {
    /// How many permits the CPU gate allows now: a backlog tier's under the
    /// ceiling, or `fewest` from the floor while no background tier of the
    /// user's runs and no waiter is served first (021 D18).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn gated(
        &mut self,
        others: &[Mark],
        in_use: usize,
        want: usize,
        ask: Ask,
        rank: i64,
        fewest: usize,
        now: i64,
    ) -> usize {
        let cores = self.cores();
        let background = ask.kind == Kind::Backlog;
        let busy = match cores {
            Some(c) if background => self.cpu.busy(c, now),
            _ => None,
        };
        self.gate = Some(Gate {
            busy_cores: cores.map(|c| gated_cores(others, c, busy)),
            cpus: self.config.cpus,
            host_slots: self.config.host_slots,
            grants: others.iter().map(|m| m.grant).sum(),
        });
        self.floored = false;
        self.host_read = busy.is_some();
        let Some(cores) = cores else {
            return want;
        };
        let slots = self.config.host_slots;
        if !background {
            return gated_permits(others, cores, in_use, slots, want, None);
        }
        let ceiling = Some(Background {
            busy,
            ceiling: self.ceiling,
        });
        let permits = gated_permits(others, cores, in_use, slots, want, ceiling);
        if permits >= fewest || self.background_held() > 0 {
            return permits;
        }
        let quiet = others
            .iter()
            .all(|o| background_of(o) == 0 && !served_before(o, ask.lane, rank));
        if !quiet {
            return permits;
        }
        self.floored = true;
        fewest
    }

    /// The look ends the wait: it got its share, or the floor served it.
    pub(super) fn served(&self, grant: usize, entitled: usize, in_use: usize) -> bool {
        grant >= entitled.max(usize::from(in_use == 0)) || (grant > 0 && self.floored)
    }

    pub(super) fn log_refusal(&mut self, plan: &Plan, grant: usize) -> Option<String> {
        let (gated, fewest, target, now) = (plan.gated, plan.fewest, plan.target, plan.now);
        self.refusal = (grant == 0).then(|| refusal_of(gated, fewest, target));
        let mut line = None;
        if grant > 0 {
            line = self.episodes.as_mut().and_then(|e| e.granted(now));
        }
        if gated >= fewest || target < fewest || !self.host_read {
            return line;
        }
        let busy = self.gate.and_then(|g| g.busy_cores)?;
        let (ceiling, share, cpus) = (self.ceiling, self.config.background_share, self.config.cpus);
        let episodes = self.episodes.as_mut()?;
        episodes.refused(now, || ceiling_refusal_line(busy, ceiling, share, cpus))
    }
}
