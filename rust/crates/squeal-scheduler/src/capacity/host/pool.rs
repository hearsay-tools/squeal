//! One worktree's pool state between looks (TS `LockFilePool`, 0.1.812).

use super::cpu::Cpu;
use super::gate::{DEFAULT_BACKGROUND_SHARE, Episodes, background_ceiling, is_background_share};
use super::{Config, HostCpu, Kind, MARK_FRESH_MS, Mark, TreeCpu, Update};
use std::collections::BTreeMap;

/// A held lease: its permits are the caller's, its bookkeeping is here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LeaseId(pub(super) u64);

/// A tier that runs without a lease, an edit's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EditId(pub(super) u64);

#[derive(Clone, Copy, Debug)]
pub(super) struct Lease {
    pub grant: usize,
    pub want: usize,
    pub kind: Kind,
}

/// The pure state of one worktree's permit pool. Every call takes the
/// wall-clock `now` in epoch ms. Not `Sync`: one owner calls it in order.
pub struct Pool {
    pub(super) config: Config,
    pub(super) ceiling: f64,
    pub(super) leases: BTreeMap<LeaseId, Lease>,
    pub(super) edits: BTreeMap<EditId, usize>,
    next: u64,
    pub(super) cpu: Cpu,
    pub(super) since: Option<i64>,
    pub(super) pending: usize,
    pub(super) slow_waiting: bool,
    pub(super) least: usize,
    pub(super) idle_since: Option<i64>,
    pub(super) ticking: bool,
    pub(super) mark: Option<Mark>,
    pub(super) gate: Option<super::Gate>,
    pub(super) refusal: Option<super::Refusal>,
    pub(super) quiet: (usize, Option<i64>),
    pub(super) floored: bool,
    pub(super) host_read: bool,
    pub(super) episodes: Option<Episodes>,
    pub(super) closed: bool,
}

impl Pool {
    /// A pool for `config`. Without a tree there is no host reading either,
    /// so no CPU gate and no `cores` in the mark (TS no-tree state). The
    /// first window starts now.
    pub fn new(
        mut config: Config,
        tree: Option<Box<dyn TreeCpu + Send>>,
        host: Option<Box<dyn HostCpu + Send>>,
        now: i64,
    ) -> Self {
        config.host_slots = config.host_slots.max(1);
        if !is_background_share(config.background_share) {
            config.background_share = DEFAULT_BACKGROUND_SHARE;
        }
        let mut pool = Self {
            ceiling: background_ceiling(config.background_share, config.cpus),
            episodes: config.log.then(Episodes::default),
            config,
            leases: BTreeMap::new(),
            edits: BTreeMap::new(),
            next: 0,
            cpu: Cpu::new(tree, host),
            since: None,
            pending: 0,
            slow_waiting: false,
            least: 1,
            idle_since: None,
            ticking: false,
            mark: None,
            gate: None,
            refusal: None,
            quiet: (0, None),
            floored: false,
            host_read: false,
            closed: false,
        };
        pool.cpu.read(now);
        pool
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// The busy CPUs below which a background tier takes a permit.
    pub fn ceiling(&self) -> f64 {
        self.ceiling
    }

    /// The most permits one tier can ever hold: the slots, under the
    /// project's cap (row 026-33). A tier's fewest workers stop here, so
    /// width planning can tell a permanent cap from contention.
    pub fn most(&self) -> usize {
        match &self.config.project {
            Some(p) if p.slots >= 1 => self.config.host_slots.min(p.slots),
            _ => self.config.host_slots,
        }
    }

    /// The mark last stated; `None` while there is none to keep.
    pub fn mark(&self) -> Option<&Mark> {
        self.mark.as_ref()
    }

    /// What the last look read; `None` before the first.
    pub fn gate(&self) -> Option<super::Gate> {
        self.gate
    }

    /// Why the last backlog look got nothing; `None` after a grant.
    pub fn refusal(&self) -> Option<super::Refusal> {
        self.refusal
    }

    /// A tier runs: the caller ticks `refresh` every `MARK_REFRESH_MS`.
    pub fn ticking(&self) -> bool {
        self.ticking
    }

    /// The permits a lease holds now.
    pub fn grant(&self, lease: LeaseId) -> Option<usize> {
        self.leases.get(&lease).map(|l| l.grant)
    }

    pub(super) fn peek(&self) -> u64 {
        self.next
    }

    pub(super) fn bump(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    pub(super) fn end_quiet(&mut self) {
        self.quiet = (0, None);
    }

    pub(super) fn active(&self) -> bool {
        !self.leases.is_empty() || !self.edits.is_empty()
    }

    pub(super) fn marked(&self) -> bool {
        self.active() || self.pending > 0 || self.since.is_some() || self.quiet.0 > 0
    }

    pub(super) fn activate(&mut self, now: i64) {
        if self.ticking {
            return;
        }
        self.cpu.restart(now);
        self.ticking = true;
    }

    pub(super) fn deactivate(&mut self, now: i64) -> Update {
        self.ticking = false;
        self.cpu.measured = None;
        if !self.closed && self.quiet.0 > 0 {
            self.republish(now)
        } else {
            self.clear()
        }
    }

    /// A waiter that neither held a lease nor looked for 30 s is no longer one.
    pub(super) fn forget(&mut self, now: i64) -> bool {
        let Some(idle) = self.idle_since else {
            return false;
        };
        if !self.leases.is_empty() || now - idle < MARK_FRESH_MS {
            return false;
        }
        let waited = self.since.is_some() || self.pending > 0;
        self.since = None;
        self.pending = 0;
        waited
    }

    /// This pool's cores: as measured, else one per worker; `None` without a tree.
    pub(super) fn cores(&self) -> Option<f64> {
        self.cpu
            .cores(self.in_use() + self.edits.values().sum::<usize>())
    }

    pub(super) fn in_use(&self) -> usize {
        self.leases.values().map(|l| l.grant).sum()
    }

    pub(super) fn background_held(&self) -> usize {
        self.leases
            .values()
            .filter(|l| l.kind == Kind::Backlog)
            .map(|l| l.grant)
            .sum()
    }

    /// What the held leases' tiers want, each at least what it holds.
    pub(super) fn demand(&self) -> usize {
        self.leases.values().map(|l| l.want.max(l.grant)).sum()
    }

    pub(super) fn state_mark(&self, want: usize, grant: usize) -> Mark {
        let waiting = self.since.is_some();
        Mark {
            id: self.config.id.clone(),
            want,
            grant,
            since: self.since,
            slow: waiting && self.slow_waiting,
            least: if waiting { self.least } else { 1 },
            project: self.config.project.clone(),
            cores: self.cores(),
            background: Some(self.background_held()),
        }
    }

    pub(super) fn publish(&mut self, want: usize, grant: usize) -> Update {
        let mark = self.state_mark(want, grant);
        self.mark = Some(mark.clone());
        Update::Write(mark)
    }

    pub(super) fn republish(&mut self, now: i64) -> Update {
        self.forget(now);
        self.publish(self.demand() + self.pending + self.quiet.0, self.in_use())
    }

    pub(super) fn clear(&mut self) -> Update {
        self.mark = None;
        Update::Clear
    }
}
