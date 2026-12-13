//! First Stop under a checked no-engine owner. Keep only comparisons and H
//! progress across calls. No authority, receipt or projected answer parks.
use super::*;
use crate::{
    hook_presence::{Decision, Ensure, Git},
    service::hooks::{EventFence, drive::slow::observer},
    socket::{Settings, native::Prior},
};
use squeal_json::{Value, to_string};
use squeal_keys::digest::sha256;
use std::os::unix::fs::MetadataExt;

pub(in crate::service) enum FirstStep {
    Delay(FirstResume, u32),
    Tree(FirstTree, Instant),
    Done(Reply),
}

pub(in crate::service) struct FirstResume {
    machine: stop::Fast,
    absence: consumers::Absence,
    clock: Clock,
    deadline: Instant,
    inputs: [u8; 32],
    binding: [u8; 32],
    head: Option<Option<String>>,
}

// A literal root and clone id can survive reinitialization. Bind the
// validated Main file too. Never open a second descriptor on the database.
fn inputs(scratch: &Scratch, settings: &Settings) -> Result<[u8; 32]> {
    let main = scratch
        .database(StoreKind::Main)
        .and_then(|p| p.symlink_metadata())
        .map_err(unavailable)?;
    let params = settings.params(Value::Null).map_err(unavailable)?;
    Ok(sha256(&[
        &main.dev().to_be_bytes(),
        &main.ino().to_be_bytes(),
        to_string(&params).as_bytes(),
    ]))
}

pub(in crate::service) struct FirstTree(FirstResume, Instant);

impl FirstTree {
    /// Once, after releasing the Call and private lifetime. Cache even a
    /// missed Git sub-budget; never retry or accept a HEAD from the client.
    pub(in crate::service) fn outside(
        self,
        scratch: &Scratch,
        settings: &Settings,
    ) -> Result<FirstResume> {
        let Self(mut state, by) = self;
        if inputs(scratch, settings)? != state.inputs {
            return Err(Refusal::Conflict);
        }
        state.head = Some(match (Git { scratch, settings }).clean_head(by) {
            Ok(head) => head,
            Err(e) if e.kind() == io::ErrorKind::TimedOut => None,
            Err(e) => return Err(unavailable(e)),
        });
        Ok(state)
    }
}

impl FirstResume {
    /// Charge to 213 in addition to its own original hook and settings.
    pub(in crate::service) fn retention(&self) -> usize {
        let (key, last) = self.absence.wire();
        let id = key.identity();
        [
            id.worktree_id.capacity(),
            id.session_id.capacity(),
            id.agent_id.capacity(),
            last.map_or(0, |g| g.0.capacity()),
            self.head
                .as_ref()
                .and_then(Option::as_ref)
                .map_or(0, String::capacity),
        ]
        .into_iter()
        .fold(size_of::<Self>(), usize::saturating_add)
    }

    fn observe(
        &mut self,
        ctx: &Live<'_>,
        hook: &Hook,
        prior: &Prior,
        ext: &context::External,
    ) -> Result<Option<stop::Pending>> {
        let waiting = self.machine.grace(self.clock.now(), true, false).is_some();
        let (pending, held) = ctx.owner.exclusive(ctx.deadline, || {
            ctx.recheck()?;
            writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                if !self.absence.current(tx, &ctx.key)? {
                    return Ok(None);
                }
                consumers::compare_prior(tx, &ctx.key, None, hook, prior)?;
                if !waiting {
                    return Ok(Some((false, false)));
                }
                let status = ext.absent_status(tx, &ctx.key)?;
                let (fast, _) = stop_facts::stored_pending(&status.raw)?;
                Ok(Some((
                    fast || status.header.pending,
                    !status.header.holds.is_empty(),
                )))
            })
            .map_err(unavailable)?
            .ok_or(Refusal::Conflict)
        })?;
        hook_view::check_policy(ctx.env.root(), ext.policy()).map_err(unavailable)?;
        ctx.recheck()?;
        Ok(self.machine.grace(self.clock.now(), pending, held))
    }
}

impl Live<'_> {
    /// Only after checked launch suppression, with the original Prepare on
    /// every call. Reserve capacity before starting; win synchronously just
    /// before the lifecycle transition. Encode Done on this very owner.
    pub(in crate::service) fn recorded_first(
        &mut self,
        hook: &Hook,
        prior: &Prior,
        resume: Option<FirstResume>,
        win: impl FnOnce() -> Result<()>,
    ) -> Result<FirstStep> {
        let Action::Prepare(p) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        if !matches!(prior, Prior::Missing)
            || hook.agent != "main"
            || p.generation.is_some()
            || !matches!(p.event, Event::Stop { guarded: false, .. })
        {
            return Err(Refusal::Invalid);
        }
        if self.pins.is_some() {
            return Err(Refusal::Conflict);
        }
        let clock = match &resume {
            None => Step::take(self, hook)?.clock(),
            Some(r) => {
                self.deadline = self.deadline.min(r.deadline);
                r.clock
            }
        };
        if !matches!(
            self.history_presence()?.decision(),
            Decision::Stopped { .. }
        ) {
            return Err(Refusal::Unavailable);
        }
        let epoch = match &self.fence {
            EventFence::Service(f) => f.history.ok_or(Refusal::Conflict)?.epoch(),
            EventFence::Private(_) => "",
        };
        let request = FirstRequest {
            key: &self.key,
            harness: hook.harness,
            process: p.process.as_ref(),
            command: &p.command,
            at: now()?,
            end: self.deadline,
        };
        let history = self.history.as_ref().ok_or(Refusal::Unavailable)?;
        let plan = request
            .recorded_stop(self.scratch, self.env, history, Ensure::Skipped)
            .map_err(unavailable)?;
        let inputs = inputs(self.scratch, self.settings)?;
        let binding = sha256(&[
            &observer::digest(plan.external().policy()),
            &sha256(&[epoch.as_bytes()]),
            to_string(&hook.encode()?).as_bytes(),
        ]);
        let mut state = match resume {
            Some(r) if r.inputs == inputs && r.binding == binding => r,
            Some(_) => return Err(Refusal::Conflict),
            None => {
                let stop::Entry::Fast(machine) = stop::enter(
                    hook.harness,
                    &p.event,
                    false,
                    0,
                    clock.started(),
                    plan.policy().wait_ms,
                ) else {
                    return Err(Refusal::Invalid);
                };
                let absence =
                    writer::snapshot(self.scratch, StoreKind::Main, |tx| self.key.absence(tx))
                        .map_err(unavailable)?
                        .ok_or(Refusal::Conflict)?;
                FirstResume {
                    machine,
                    absence,
                    clock,
                    deadline: self.deadline,
                    inputs,
                    binding,
                    head: None,
                }
            }
        };
        if let Some(wait) = state.observe(self, hook, prior, plan.external())? {
            return Ok(FirstStep::Delay(state, wait.retry_ms));
        }
        if state.head.is_none()
            && let Some(by) = probe_by(clock, &request, &plan)?
        {
            return Ok(FirstStep::Tree(FirstTree(state, by), by));
        }
        let opening = Opening {
            request,
            plan,
            clock,
            head: state.head,
        };
        win()?;
        let (opened, (reply, _)) = opening.open(
            self.owner,
            &mut self.fence,
            self.scratch,
            self.env.root(),
            FastState {
                machine: state.machine,
                leaving_at: None,
                absence: Some(state.absence),
            },
            || Err(Refusal::Unavailable),
        )?;
        self.adopt(opened.consumer)?;
        Ok(FirstStep::Done(reply))
    }
}
