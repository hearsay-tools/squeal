//! Order the prune and run the caller's provider operation outside every registry edit.
use super::{DeleteClaim, Registry, claim::UNCHECKED, claiming, dropping_slots, forgetting_claim};
use crate::{
    lease::{is_slot, slot_expired},
    presence::{WorktreePresence, worktree_presence},
    provider::{MachineRecord, MachineResult, MachineStatus, ReleaseReason, shareable},
    prune_unused::{PruneCause, UnusedContext, shareable_causes, unused_cause},
};
use std::io;

#[derive(Debug)]
pub enum Outcome {
    Released(PruneCause),
    WouldRelease(PruneCause),
    Kept(String),
    Failed(PruneCause, String),
}
#[derive(Default, Debug)]
pub struct PruneResult {
    pub problem: Option<String>,
    pub gone: usize,
    pub unused: usize,
    pub evicted: usize,
    pub slots: usize,
    pub aborted: bool,
    pub outcomes: Vec<(MachineRecord, Outcome)>,
}
#[derive(Default)]
struct Plan {
    claim: Vec<MachineRecord>,
    slots: Vec<MachineRecord>,
    expired: Vec<MachineRecord>,
    targets: Vec<(MachineRecord, PruneCause)>,
}
fn plan(rows: Vec<MachineRecord>, ctx: UnusedContext<'_>, out: &mut PruneResult) -> Plan {
    let mut plan = Plan::default();
    let mut shared = vec![];
    let mut unused = vec![];
    for m in rows.into_iter().filter(|m| ctx.in_scope(m)) {
        if is_slot(&m) {
            if slot_expired(&m, ctx.clock) {
                plan.slots.push(m);
            }
            continue;
        }
        if let Some(name) = &m.pool
            && ctx.settings.machine_lane_of(&m).is_none()
        {
            let why = format!("orphaned: pools.json has no pool \"{name}\" of its provider");
            out.outcomes.push((m, Outcome::Kept(why)));
            continue;
        }
        let share = shareable(&m.provider, m.capabilities);
        if !share {
            match worktree_presence(&m.worktree_root) {
                WorktreePresence::Unknown => {
                    out.outcomes.push((m, Outcome::Kept(UNCHECKED.into())));
                    continue;
                }
                WorktreePresence::Gone => {
                    plan.targets.push((m, PruneCause::WorktreeRemoved));
                    continue;
                }
                WorktreePresence::Present => {}
            }
        }
        if ctx.automatic && m.scope.is_none() {
            plan.claim.push(m.clone());
        }
        if m.status == MachineStatus::Deleting {
            unused.push((m, PruneCause::Unfinished));
        } else if share {
            shared.push(m);
        } else {
            match unused_cause(&m, ctx) {
                Ok(Some(cause)) => unused.push((m, cause)),
                Err(why) => out.outcomes.push((m, Outcome::Kept(why.into()))),
                Ok(None) => {}
            }
        }
    }
    let causes = shareable_causes(&shared, ctx);
    out.gone = plan.targets.len();
    out.evicted = causes.evicted.len();
    out.unused = unused.len() + out.evicted;
    out.slots = plan.slots.len();
    plan.targets.extend(unused);
    plan.targets.extend(causes.evicted);
    plan.expired = causes.expired;
    plan
}
impl Registry<'_> {
    /// A release callback must honor this registry's cancellation flag. The callback can
    /// re-read provider settings, reattach and release; it never receives a slot record.
    pub fn prune(
        self,
        ctx: UnusedContext<'_>,
        dry_run: bool,
        mut release: impl FnMut(&MachineRecord, ReleaseReason) -> MachineResult<()>,
    ) -> io::Result<PruneResult> {
        let read = self.read();
        let mut out = PruneResult {
            problem: read.problem,
            ..Default::default()
        };
        if out.problem.is_some() {
            return Ok(out);
        }
        let plan = plan(read.machines, ctx, &mut out);
        if dry_run {
            out.outcomes.extend(
                plan.slots
                    .into_iter()
                    .map(|m| (m, Outcome::WouldRelease(PruneCause::SlotExpired))),
            );
        } else if !plan.slots.is_empty() || !plan.claim.is_empty() || !plan.expired.is_empty() {
            let changed = self.change(|rows| {
                let removed = dropping_slots(rows, &plan.slots);
                claiming(
                    rows,
                    &plan.claim,
                    ctx.automatic.then_some(ctx.clock.here),
                    &plan.expired,
                );
                removed
            });
            match changed {
                Ok(removed) => out.outcomes.extend(
                    removed
                        .into_iter()
                        .map(|m| (m, Outcome::Released(PruneCause::SlotExpired))),
                ),
                Err(_) if self.aborted() => {
                    out.aborted = true;
                    return Ok(out);
                }
                Err(e) => return Err(e),
            }
        }
        for (m, cause) in plan.targets {
            if self.aborted() {
                out.aborted = true;
                break;
            }
            if dry_run {
                out.outcomes.push((m, Outcome::WouldRelease(cause)));
                continue;
            }
            let claim = match self.claim_for_delete(&m, cause, ctx) {
                Err(_) if self.aborted() => {
                    out.aborted = true;
                    break;
                }
                Err(e) => {
                    out.outcomes
                        .push((m, Outcome::Failed(cause, format!("not claimed: {e}"))));
                    continue;
                }
                Ok(DeleteClaim::Skip) => continue,
                Ok(DeleteClaim::Kept(why)) => {
                    out.outcomes.push((m, Outcome::Kept(why)));
                    continue;
                }
                Ok(DeleteClaim::Claimed(record)) => *record,
            };
            if self.aborted() {
                out.aborted = true;
                break;
            }
            let reason = if cause == PruneCause::WorktreeRemoved {
                ReleaseReason::WorktreeRemoved
            } else {
                ReleaseReason::Unused
            };
            let result = release(&claim, reason)
                .map_err(|e| e.to_string())
                .and_then(|_| {
                    self.change(|rows| forgetting_claim(rows, &claim))
                        .map_err(|e| format!("released, not forgotten: {e}"))
                });
            if self.aborted() {
                out.aborted = true;
                break;
            }
            let outcome = match result {
                Ok(()) => Outcome::Released(cause),
                Err(e) => Outcome::Failed(cause, e),
            };
            out.outcomes.push((claim, outcome));
        }
        Ok(out)
    }
}
