//! Shareable machines are keyed by provider and machine id, never by worktree.
mod acquired;
mod clock;
mod edit;
mod evicted;
pub mod share;
pub mod slot;
use crate::{
    presence::{WorktreePresence, worktree_presence},
    provider::{MachineLease, MachineRecord, MachineStatus, probe_root},
};
pub use clock::*;
pub use edit::*;
pub use slot::*;
use squeal_json::JsString;
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MachineKey<'a> {
    pub provider: &'a JsString,
    pub id: &'a JsString,
}
impl<'a> MachineKey<'a> {
    pub fn of(m: &'a MachineRecord) -> Self {
        Self {
            provider: &m.provider,
            id: &m.id,
        }
    }
    pub fn matches(self, m: &MachineRecord) -> bool {
        &m.provider == self.provider && &m.id == self.id
    }
}
#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
pub struct MachineGroup<'a> {
    pub provider: &'a JsString,
    pub repository_key: &'a JsString,
    pub template: &'a JsString,
    pub pool: Option<&'a JsString>,
}
pub fn group_of(m: &MachineRecord) -> MachineGroup<'_> {
    MachineGroup {
        provider: &m.provider,
        repository_key: &m.repository_key,
        template: &m.template,
        pool: m.pool.as_ref(),
    }
}
impl MachineGroup<'_> {
    fn candidate(self, m: &MachineRecord) -> bool {
        self == group_of(m) && m.status != MachineStatus::Deleting && m.shareable()
    }
}
#[derive(Clone, Copy)]
pub struct Claimant<'a> {
    pub worktree_id: &'a str,
    pub worktree_root: &'a Path,
    pub group: MachineGroup<'a>,
}
impl Claimant<'_> {
    pub fn lease(self, clock: LeaseClock<'_>) -> MachineLease {
        clock
            .owner(self.worktree_id)
            .lease(self.worktree_root, clock.now)
    }
}

pub fn last_active(m: &MachineRecord) -> f64 {
    m.detached_at
        .unwrap_or(0.)
        .max(m.last_used_at)
        .max(m.lease.as_ref().map_or(0., |l| l.lease_seen_at))
}
pub fn unleased_since(m: &MachineRecord) -> f64 {
    m.detached_at
        .filter(|_| m.lease.is_none())
        .unwrap_or_else(|| last_active(m))
}

/// First matching owner, then affinity and newest use. Equal keys keep registry order.
pub fn pick_for_claim<'a>(
    rows: &'a [MachineRecord],
    claimant: Claimant<'_>,
    clock: LeaseClock<'_>,
) -> Option<&'a MachineRecord> {
    let group = rows.iter().filter(|m| claimant.group.candidate(m));
    let owner = clock.owner(claimant.worktree_id);
    group.clone().find(|m| owner.owns(m)).or_else(|| {
        group
            .filter(|m| held_by(m, clock).is_none())
            .min_by(|a, b| {
                (a.last_worktree_id != claimant.worktree_id)
                    .cmp(&(b.last_worktree_id != claimant.worktree_id))
                    .then_with(|| last_active(b).total_cmp(&last_active(a)))
            })
    })
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeepCap {
    pub keep: usize,
    pub keep_hours: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Age,
    Keep,
}
#[derive(Clone, Copy, Debug)]
pub struct Eviction<'a> {
    pub record: &'a MachineRecord,
    pub why: Why,
    pub idle_ms: f64,
    pub gone: bool,
}

pub fn evictions<'a>(
    rows: &'a [MachineRecord],
    group: MachineGroup<'_>,
    cap: KeepCap,
    clock: LeaseClock<'_>,
) -> Vec<Eviction<'a>> {
    let mut aged = Vec::new();
    let mut rest = Vec::new();
    for record in rows
        .iter()
        .filter(|r| group.candidate(r) && held_by(r, clock).is_none())
    {
        let idle_ms = (clock.now as f64 - unleased_since(record)).max(0.);
        let gone = record.scope.as_ref().is_some_and(|s| s == clock.here)
            && probe_root(&record.worktree_root, worktree_presence) == WorktreePresence::Gone;
        let by_age = cap.keep_hours > 0. && idle_ms >= cap.keep_hours * 3_600_000.;
        let why = if by_age { Why::Age } else { Why::Keep };
        let target = if by_age { &mut aged } else { &mut rest };
        target.push(Eviction {
            record,
            why,
            idle_ms,
            gone,
        });
    }
    rest.sort_by(|a, b| {
        b.gone
            .cmp(&a.gone)
            .then_with(|| unleased_since(a.record).total_cmp(&unleased_since(b.record)))
    });
    rest.truncate(rest.len().saturating_sub(cap.keep));
    aged.extend(rest);
    aged
}
