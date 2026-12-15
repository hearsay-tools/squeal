use super::{Registry, WorktreeKey, forgetting_claim};
use crate::{
    lease::{held_by, is_slot},
    presence::{WorktreePresence, worktree_presence},
    provider::{MachineRecord, MachineResult, MachineStatus, shareable},
    prune_unused::{PruneCause, UnusedContext, still_unused, used_again},
};
use std::io;

pub(super) const UNCHECKED: &str = "its worktree could not be checked";
#[derive(Debug)]
pub enum DeleteClaim {
    Skip,
    Kept(String),
    Claimed(Box<MachineRecord>),
}

fn recheck(
    read: &MachineRecord,
    now: &MachineRecord,
    cause: PruneCause,
    ctx: UnusedContext<'_>,
) -> Result<(), String> {
    if read.id != now.id {
        return Err(format!("replaced by machine {}", now.id));
    }
    if now.status == MachineStatus::Deleting {
        return Ok(());
    }
    match cause {
        PruneCause::Unused { .. } => still_unused(read, now, ctx),
        PruneCause::Evicted { .. } if used_again(read, now) => Err("it was used again"),
        PruneCause::Evicted { .. } if held_by(now, ctx.clock).is_some() => {
            Err("it is leased again")
        }
        PruneCause::Evicted { .. } => Ok(()),
        PruneCause::Unfinished => Err("it was used again"),
        PruneCause::WorktreeRemoved => match worktree_presence(&now.worktree_root) {
            WorktreePresence::Present => Err("its worktree is there again"),
            WorktreePresence::Unknown => Err(UNCHECKED),
            WorktreePresence::Gone => Ok(()),
        },
        PruneCause::SlotExpired => unreachable!("slots are dropped without a provider"),
    }
    .map_err(String::from)
}
impl Registry<'_> {
    /// A daemon that meets a prune's claim never reuses it. Run the provider outside the
    /// registry lock; an error or cancellation leaves that exact claim for a later prune.
    pub fn claim_before_use<'k>(
        self,
        key: impl Into<WorktreeKey<'k>>,
        at: i64,
        release_unused: impl FnOnce(&MachineRecord) -> MachineResult<()>,
        log: impl FnOnce(&str),
    ) -> MachineResult<Option<String>> {
        let Some(claim) = self
            .claim_for_use(key, at)?
            .filter(|m| m.status == MachineStatus::Deleting)
        else {
            return Ok(None);
        };
        release_unused(&claim)?;
        self.change(|rows| forgetting_claim(rows, &claim))?;
        log(&format!(
            "remote machine {} was being deleted; released it, acquiring another",
            claim.id
        ));
        Ok(Some(claim.id))
    }
    /// Revalidate the chosen record under the same lock as the transition to deleting.
    pub fn claim_for_delete(
        self,
        read: &MachineRecord,
        cause: PruneCause,
        ctx: UnusedContext<'_>,
    ) -> io::Result<DeleteClaim> {
        if is_slot(read) || cause == PruneCause::SlotExpired {
            return Ok(DeleteClaim::Skip);
        }
        let shared = shareable(&read.provider, read.capabilities);
        self.change(|rows| {
            let Some(m) = rows.iter_mut().find(|r| {
                r.provider == read.provider
                    && if shared {
                        r.id == read.id
                    } else {
                        r.worktree_id == read.worktree_id
                    }
            }) else {
                return DeleteClaim::Skip;
            };
            if !ctx.in_scope(m) {
                return DeleteClaim::Skip;
            }
            if let Err(why) = recheck(read, m, cause, ctx) {
                return DeleteClaim::Kept(why);
            }
            m.status = MachineStatus::Deleting;
            DeleteClaim::Claimed(Box::new(m.clone()))
        })
    }
}
