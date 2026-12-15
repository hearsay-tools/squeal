use super::*;
use crate::registry::Registry;
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Release {
    Sleeping,
    Detached,
}
#[derive(Default, Debug)]
pub struct Released {
    pub released: Option<MachineRecord>,
    pub evicted: Vec<MachineRecord>,
    pub slot: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Renewal {
    pub machine: bool,
    pub slot: bool,
}

impl Registry<'_> {
    pub fn claim_lease(
        self,
        claimant: Claimant<'_>,
        clock: LeaseClock<'_>,
    ) -> io::Result<Option<MachineRecord>> {
        self.change(|rows| {
            let mut claimed = pick_for_claim(rows, claimant, clock)?.clone();
            claimed.worktree_id = claimant.worktree_id.into();
            claimed.worktree_root = claimant.worktree_root.to_string_lossy().as_ref().into();
            claimed.scope = Some(clock.here.into());
            claimed.last_worktree_id = claimant.worktree_id.into();
            claimed.status = MachineStatus::Awake;
            claimed.last_used_at = clock.now as f64;
            claimed.lease = Some(claimant.lease(clock));
            for m in rows
                .iter_mut()
                .filter(|m| MachineKey::of(&claimed).matches(m))
            {
                m.clone_from(&claimed);
            }
            Some(claimed)
        })
    }
    /// A carried slot is independent: report both outcomes even if the machine disappeared.
    pub fn renew_lease(
        self,
        key: MachineKey<'_>,
        owner: LeaseOwner<'_>,
        at: i64,
        slot: Option<SlotKey<'_>>,
    ) -> io::Result<Renewal> {
        self.change(|rows| {
            let mut result = Renewal {
                machine: false,
                slot: slot.is_none(),
            };
            for m in rows {
                if m.status == MachineStatus::Deleting || !owner.owns(m) {
                    continue;
                }
                if key.matches(m) {
                    result.machine = true;
                } else if slot.is_some_and(|s| s.matches(m)) {
                    result.slot = true;
                } else {
                    continue;
                }
                m.lease.as_mut().expect("owned").lease_seen_at = at as f64;
            }
            result
        })
    }
    pub fn release_lease(
        self,
        key: MachineKey<'_>,
        worktree_id: &str,
        clock: LeaseClock<'_>,
        status: Release,
        cap: KeepCap,
        slot: Option<SlotKey<'_>>,
    ) -> io::Result<Released> {
        self.change(|rows| {
            let owner = clock.owner(worktree_id);
            let mut result = Released::default();
            if let Some(slot) = slot {
                result.slot = slot.remove(rows, owner);
            }
            for m in rows
                .iter_mut()
                .filter(|m| key.matches(m) && m.status != MachineStatus::Deleting && owner.owns(m))
            {
                m.status = match status {
                    Release::Sleeping => MachineStatus::Sleeping,
                    Release::Detached => MachineStatus::Detached,
                };
                m.lease = None;
                m.detached_at = Some(clock.now as f64);
                result.released = Some(m.clone());
            }
            let Some(m) = result
                .released
                .as_ref()
                .or_else(|| rows.iter().find(|m| key.matches(m)))
            else {
                return result;
            };
            if !m.shareable() {
                return result;
            }
            result.evicted = evictions(rows, group_of(m), cap, clock)
                .into_iter()
                .map(|e| {
                    let mut doomed = e.record.clone();
                    doomed.status = MachineStatus::Deleting;
                    doomed
                })
                .collect();
            for m in rows {
                if let Some(doomed) = result.evicted.iter().find(|e| MachineKey::of(e).matches(m)) {
                    m.clone_from(doomed);
                }
            }
            result
        })
    }
}
