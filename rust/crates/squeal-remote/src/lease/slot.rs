//! A slot is a v1 record but never a machine, even to a legacy reader.
use super::{LeaseClock, LeaseOwner, held_by};
pub use crate::provider::SLOT_PROVIDER;
use crate::{
    provider::{MachineRecord, MachineStatus, STATIC_CAPABILITIES},
    registry::Registry,
};
use std::{collections::HashSet, io, path::Path};

pub fn is_slot(m: &MachineRecord) -> bool {
    m.provider == SLOT_PROVIDER
}
pub fn slot_id(pool: &str, index: f64) -> String {
    format!("{SLOT_PROVIDER}:{pool}:{}", squeal_json::number(index))
}
pub fn slot_expired(m: &MachineRecord, clock: LeaseClock<'_>) -> bool {
    held_by(m, clock).is_none()
}
pub fn slots_of<'a>(
    rows: &'a [MachineRecord],
    pool: &str,
    clock: LeaseClock<'_>,
) -> Vec<&'a MachineRecord> {
    let mut held: Vec<_> = rows
        .iter()
        .filter(|r| {
            is_slot(r) && r.pool.as_ref().is_some_and(|p| p == pool) && !slot_expired(r, clock)
        })
        .collect();
    held.sort_by(|a, b| {
        a.slot_index
            .unwrap_or_default()
            .total_cmp(&b.slot_index.unwrap_or_default())
    });
    held
}
#[derive(Clone, Copy, Debug)]
pub struct SlotKey<'a>(pub &'a str);
impl SlotKey<'_> {
    pub fn matches(self, m: &MachineRecord) -> bool {
        is_slot(m) && m.id == self.0
    }
    pub(super) fn remove(self, rows: &mut Vec<MachineRecord>, owner: LeaseOwner<'_>) -> bool {
        let before = rows.len();
        rows.retain(|m| !self.matches(m) || !owner.owns(m));
        before != rows.len()
    }
}
#[derive(Debug)]
pub enum SlotClaim {
    Held(Box<MachineRecord>),
    Full { leased: usize, max_leases: usize },
    Uncapped,
}
#[derive(Clone, Copy)]
pub struct SlotClaimant<'a> {
    pub pool: &'a str,
    pub repository_key: &'a str,
    pub worktree_id: &'a str,
    pub worktree_root: &'a Path,
}
impl<'a> SlotClaimant<'a> {
    pub fn new(
        pool: &'a str,
        repository_key: &'a str,
        worktree_id: &'a str,
        worktree_root: &'a Path,
    ) -> Self {
        Self {
            pool,
            repository_key,
            worktree_id,
            worktree_root,
        }
    }
    fn record(self, clock: LeaseClock<'_>, index: f64, created_at: f64) -> MachineRecord {
        MachineRecord {
            provider: SLOT_PROVIDER.into(),
            id: slot_id(self.pool, index).into(),
            pool: Some(self.pool.into()),
            slot_index: Some(index),
            worktree_id: self.worktree_id.into(),
            worktree_root: self.worktree_root.to_string_lossy().as_ref().into(),
            repository_key: self.repository_key.into(),
            scope: Some(clock.here.into()),
            status: MachineStatus::Awake,
            created_at,
            last_used_at: clock.now as f64,
            detached_at: None,
            lease: Some(
                clock
                    .owner(self.worktree_id)
                    .lease(self.worktree_root, clock.now),
            ),
            destination: Default::default(),
            ssh_args: vec![],
            places: Default::default(),
            capabilities: STATIC_CAPABILITIES,
            state: None,
            template: Default::default(),
            last_worktree_id: self.worktree_id.into(),
            original: Default::default(),
        }
    }
}
impl Registry<'_> {
    pub fn claim_slot(
        self,
        claimant: SlotClaimant<'_>,
        clock: LeaseClock<'_>,
        max_leases: impl FnOnce() -> Option<usize>,
    ) -> io::Result<SlotClaim> {
        self.change(|rows| {
            let in_pool = |m: &MachineRecord| {
                is_slot(m) && m.pool.as_ref().is_some_and(|p| p == claimant.pool)
            };
            rows.retain(|m| !in_pool(m) || !slot_expired(m, clock));
            let own = rows
                .iter()
                .position(|m| in_pool(m) && clock.owner(claimant.worktree_id).owns(m));
            let Some(max_leases) = max_leases() else {
                if let Some(i) = own {
                    rows.remove(i);
                }
                return SlotClaim::Uncapped;
            };
            if let Some(i) = own {
                let mut slot = claimant.record(
                    clock,
                    rows[i].slot_index.unwrap_or_default(),
                    rows[i].created_at,
                );
                slot.original = std::mem::take(&mut rows[i].original);
                rows[i] = slot.clone();
                return SlotClaim::Held(Box::new(slot));
            }
            let held = rows.iter().filter(|m| in_pool(m));
            let leased = held.clone().count();
            if leased >= max_leases {
                return SlotClaim::Full { leased, max_leases };
            }
            // With `leased` occupants, the first free index is at most `leased`.
            // Never narrow the registry's JS numbers outside this search range.
            let taken: HashSet<_> = held
                .filter_map(|m| m.slot_index)
                .filter(|n| n.fract() == 0. && (0.0..=leased as f64).contains(n))
                .map(|n| n as usize)
                .collect();
            let mut i = 0usize;
            while taken.contains(&i) {
                i += 1;
            }
            let slot = claimant.record(clock, i as f64, clock.now as f64);
            rows.push(slot.clone());
            SlotClaim::Held(Box::new(slot))
        })
    }
    pub fn renew_slot(self, key: SlotKey<'_>, owner: LeaseOwner<'_>, at: i64) -> io::Result<bool> {
        self.change(|rows| {
            let mut held = false;
            for m in rows.iter_mut().filter(|m| key.matches(m) && owner.owns(m)) {
                m.lease.as_mut().expect("owned").lease_seen_at = at as f64;
                held = true;
            }
            held
        })
    }
    pub fn release_slot(self, key: SlotKey<'_>, owner: LeaseOwner<'_>) -> io::Result<bool> {
        self.change(|rows| key.remove(rows, owner))
    }
}
