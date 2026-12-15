//! Order the prune and run the caller's provider operation outside every registry edit.
use super::{DeleteClaim, Registry, claim::UNCHECKED, claiming, dropping_slots, forgetting_claim};
use crate::{
    lease::{is_slot, slot_expired},
    presence::{WorktreePresence, worktree_presence},
    provider::{MachineRecord, MachineResult, MachineStatus, ReleaseReason, probe_root},
    prune_unused::{PruneCause, UnusedContext, shareable_causes, unused_cause},
};
use squeal_json::JsString;
use std::{fmt, io, sync::mpsc, thread, time::Duration};

/// Preserve registry names through the boxed provider error boundary. Only
/// display to a text stream replaces unpaired UTF-16 code units.
#[derive(Debug)]
pub struct PruneError(pub JsString);
impl fmt::Display for PruneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl std::error::Error for PruneError {}
impl PruneError {
    pub fn starts_with(&self, prefix: &str) -> bool {
        self.0
            .units()
            .take(prefix.encode_utf16().count())
            .eq(prefix.encode_utf16())
    }
}
impl PartialEq<str> for PruneError {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

#[derive(Debug)]
pub enum Outcome {
    Released(PruneCause),
    WouldRelease(PruneCause),
    Kept(JsString),
    Failed(PruneCause, PruneError),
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
    gone: usize,
    evicted: usize,
    claim: Vec<MachineRecord>,
    slots: Vec<MachineRecord>,
    expired: Vec<MachineRecord>,
    targets: Vec<(MachineRecord, PruneCause)>,
}
fn plan(
    rows: Vec<MachineRecord>,
    ctx: UnusedContext<'_>,
    note: &mut impl FnMut(MachineRecord, Outcome),
) -> Plan {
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
            let mut why = JsString::from("orphaned: pools.json has no pool \"");
            why.push_js(name);
            why.push_str("\" of its provider");
            note(m, Outcome::Kept(why));
            continue;
        }
        let share = m.shareable();
        if !share {
            match probe_root(&m.worktree_root, worktree_presence) {
                WorktreePresence::Unknown => {
                    note(m, Outcome::Kept(UNCHECKED.into()));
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
                Err(why) => note(m, Outcome::Kept(why.into())),
                Ok(None) => {}
            }
        }
    }
    let causes = shareable_causes(&shared, ctx);
    plan.gone = plan.targets.len();
    plan.evicted = causes.evicted.len();
    plan.targets.extend(unused);
    plan.targets.extend(causes.evicted);
    plan.expired = causes.expired;
    plan
}
// One outstanding release, and only the pruning caller may forget its claim. The worker
// owns the callback, not the registry; dropping the receiver abandons a late result.
fn releaser(
    db: Registry<'_>,
    release: impl FnMut(&MachineRecord, ReleaseReason) -> MachineResult<()> + Send + 'static,
) -> impl FnMut(&MachineRecord, ReleaseReason) -> MachineResult<()> {
    let (request, work) = mpsc::channel::<(MachineRecord, ReleaseReason)>();
    let (complete, answer) = mpsc::channel();
    let mut pending = Some((release, work, complete));
    move |claim: &MachineRecord, reason| {
        if db.cancelled.is_none() {
            return pending.as_mut().expect("inline callback").0(claim, reason);
        }
        if let Some((mut release, work, complete)) = pending.take() {
            thread::Builder::new()
                .name("prune-release".into())
                .spawn(move || {
                    for (claim, reason) in work {
                        if complete.send(release(&claim, reason)).is_err() {
                            break;
                        }
                    }
                })?;
        }
        if db.aborted() {
            return Err("release aborted".into());
        }
        request
            .send((claim.clone(), reason))
            .map_err(|_| "release worker stopped")?;
        while !db.aborted() {
            match answer.recv_timeout(Duration::from_millis(5)) {
                Ok(result) => return result,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("release worker stopped".into());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => (),
            }
        }
        Err("release aborted".into())
    }
}

impl Registry<'_> {
    /// A callback may outlive cancellation. Give the provider its own copy of the
    /// cancellation signal so it can also stop the underlying request.
    pub fn prune(
        self,
        ctx: UnusedContext<'_>,
        dry_run: bool,
        callback: impl FnMut(&MachineRecord, ReleaseReason) -> MachineResult<()> + Send + 'static,
    ) -> io::Result<PruneResult> {
        self.prune_reporting(ctx, dry_run, callback, |_, _| {})
    }

    /// Report in decision order, outside registry locks, before the next claim.
    pub fn prune_reporting(
        self,
        ctx: UnusedContext<'_>,
        dry_run: bool,
        callback: impl FnMut(&MachineRecord, ReleaseReason) -> MachineResult<()> + Send + 'static,
        mut report: impl FnMut(&MachineRecord, &Outcome),
    ) -> io::Result<PruneResult> {
        let read = self.read();
        let mut out = PruneResult {
            problem: read.problem,
            ..Default::default()
        };
        if out.problem.is_some() {
            return Ok(out);
        }
        let mut note = |row: MachineRecord, outcome: Outcome| {
            report(&row, &outcome);
            out.outcomes.push((row, outcome));
        };
        let plan = plan(read.machines, ctx, &mut note);
        out.gone = plan.gone;
        out.evicted = plan.evicted;
        out.unused = plan.targets.len() - plan.gone;
        out.slots = plan.slots.len();
        if dry_run {
            for m in plan.slots {
                note(m, Outcome::WouldRelease(PruneCause::SlotExpired));
            }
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
                Ok(removed) => {
                    for m in removed {
                        note(m, Outcome::Released(PruneCause::SlotExpired));
                    }
                }
                Err(_) if self.aborted() => {
                    out.aborted = true;
                    return Ok(out);
                }
                // Best effort: no removal was published. Individual claims can still succeed.
                Err(_) => (),
            }
        }
        let mut release = releaser(self, callback);
        for (m, cause) in plan.targets {
            if self.aborted() {
                out.aborted = true;
                break;
            }
            if dry_run {
                note(m, Outcome::WouldRelease(cause));
                continue;
            }
            let claim = match self.claim_for_delete(&m, cause, ctx) {
                Err(_) if self.aborted() => {
                    out.aborted = true;
                    break;
                }
                Err(e) => {
                    note(
                        m,
                        Outcome::Failed(cause, PruneError(format!("not claimed: {e}").into())),
                    );
                    continue;
                }
                Ok(DeleteClaim::Skip) => continue,
                Ok(DeleteClaim::Kept(why)) => {
                    note(m, Outcome::Kept(why.into()));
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
                .map_err(|e| match e.downcast::<PruneError>() {
                    Ok(reason) => *reason,
                    Err(other) => PruneError(other.to_string().into()),
                })
                .and_then(|_| {
                    self.change(|rows| forgetting_claim(rows, &claim))
                        .map_err(|e| PruneError(format!("released, not forgotten: {e}").into()))
                });
            if self.aborted() {
                out.aborted = true;
                break;
            }
            let outcome = match result {
                Ok(()) => Outcome::Released(cause),
                Err(e) => Outcome::Failed(cause, e),
            };
            note(claim, outcome);
        }
        Ok(out)
    }
}
