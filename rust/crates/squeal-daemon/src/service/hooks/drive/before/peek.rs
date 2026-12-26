use super::*;
use crate::{
    context,
    delivery::Delta,
    hook_read::{self, Compare, Guard},
};
use squeal_hooks::{
    PiRegistration,
    before::{self, Consumer, Decision, Immediate, Peek},
};
use squeal_policy::{LoadedPolicy, load_bounded_policy};
use std::{io, time::Instant};

pub(super) fn edit<'a>(
    ctx: &mut Live<'a>,
    step: &Step<'_>,
    lease: Lease<'a>,
    allow: Reply,
) -> Result<Reply> {
    // An edit does not depend on resolving the tool cwd or reading a package manifest.
    let root = ctx.env.root();
    let policy = load_bounded_policy(root).map_err(|_| Refusal::Unavailable)?;
    let h = step.entry().harness;
    let p = step.prepare();
    let plan = before::plan(
        h,
        &p.event,
        before::Policy {
            on_regression: policy
                .policy
                .get("interrupt")
                .and_then(|i| i["onRegression"].as_bool())
                .ok_or(Refusal::Invalid)?,
            deny_when_current: false,
        },
        None,
    );
    if matches!(plan, Plan::Resume) {
        return resume_turn(ctx, lease, allow);
    }
    let lease = if ctx.history.is_none() {
        match quiet(ctx, step, lease)? {
            Asked::Nothing(reply) => return Ok(reply),
            Asked::Doubt(lease) => lease,
        }
    } else {
        lease
    };
    // Read again while the results move, also when the engine has not published
    // what moved. The second run of a new failure does both (032-904), and a
    // refusal lets the edit through (032-954, 032-958). An engine that does not
    // answer then leaves it to the recorded results, as in the first read.
    let mut reads = 0;
    let (delta, guard, unanswered) = loop {
        reads += 1;
        let began = Instant::now();
        match read(ctx, step, &policy) {
            Ok(read) => break read,
            Err(mut miss) => {
                miss.moved &= ctx.history.is_none();
                // The edit waits. So a new read has to end before this hook
                // gives up on an engine that does not answer.
                let end = ctx.deadline;
                let kept = RECORDED - reread::ROOM;
                ctx.deadline = end.checked_sub(kept).unwrap_or(end);
                let again = reread::again(ctx, miss, reads, began);
                ctx.deadline = end;
                again?;
            }
        }
    };
    let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    if !delta.missing.is_empty() && !unanswered || delta.forget_rest {
        return Err(Refusal::Unavailable);
    }
    let prepared = delta.prepared;
    let seen = prepared
        .text
        .as_ref()
        .map_or(Peek::Silent, Peek::PassToFail);
    let reason = match plan.decide(Consumer::Available, seen, None) {
        Decision::HoldPeek { reason } if prepared.vote => Some(reason),
        Decision::Allow(Immediate::SilentPeek) => None,
        _ => return Err(Refusal::Unavailable),
    };
    ctx.presence()?;
    let reply = |report| match prepared.pi {
        Some(registration) => Reply::PiAnswer {
            generation: c.generation().clone(),
            report,
            answer: Answer::Reason(reason.clone()),
            registration,
        },
        None => answer(ctx, h, reason.clone(), report),
    };
    if prepared.vote {
        // A recovery between display and vote belongs to the next boundary.
        lease.offer(ctx, prepared.bundle, |id| reply(Some(id)))
    } else {
        let (allow, moved) = (reply(None), unanswered.then(|| reply(None)));
        let settled =
            lease
                .ordinary()
                .silent(ctx, prepared.bundle, move |tx| guard.revalidate(tx), allow);
        match (settled, moved) {
            // That engine published since. Nothing counts as told.
            (Err(Refusal::Conflict), Some(allow)) => ctx.recheck().map(|()| allow),
            (settled, _) => settled,
        }
    }
}

/// One read of the regressions, and whether the engine did not answer. It
/// offers and marks nothing, so it can be made again.
fn read(
    ctx: &Live<'_>,
    step: &Step<'_>,
    policy: &LoadedPolicy,
) -> std::result::Result<(Delta, Guard, bool), Miss> {
    // Choose once at admission. A failed live read never falls back to history.
    let mut owner = ctx
        .history
        .is_none()
        .then(|| ctx.bind_owner(unavailable))
        .transpose()?;
    let (mode, unanswered) = match &mut owner {
        // An engine that lists a large worktree does not answer in time. Then
        // tell what is recorded, as after a tool (032-630).
        Some(owner) => match owner.answers(ctx.deadline, RECORDED, Compare::OnceIfSlow, true) {
            Ok(true) => (hook_read::Mode::Fresh(owner), false),
            Ok(false) => (hook_read::Mode::Unanswered(ctx.env), true),
            Err(e) => return Err(Miss::read(e)),
        },
        None => (hook_read::Mode::History(ctx.env), false),
    };
    let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let news = hook_read::Plan::News(hook_read::News {
        event: context::Event::Peek,
        edited: false,
        at_revision: None,
        handed: step.entry().handed.then_some(c.generation()),
    });
    let (h, p) = (step.entry().harness, step.prepare());
    let (delta, guard) = ctx.project_or(h, p, mode, news, Miss::read, |read, _| {
        if read.guard.external().policy() != policy {
            return Err(io::Error::other("edit policy changed"));
        }
        read.recheck()?;
        Ok((read.delta.ok_or(io::ErrorKind::InvalidData)?, read.guard))
    })?;
    Ok((delta, guard, unanswered))
}

enum Asked<'a> {
    Nothing(Reply),
    Doubt(Lease<'a>),
}

/// Ends the hook when the store has no regression to tell (032-634). Any doubt
/// or failure leaves it to the ordinary read. It asks nothing of the engine, so
/// an edit does not wait for a listing or for a comparison with the disk.
fn quiet<'a>(ctx: &mut Live<'a>, step: &Step<'_>, lease: Lease<'a>) -> Result<Asked<'a>> {
    let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let c = c.clone();
    let h = step.entry().harness;
    let request = hook_read::Request {
        pin: &c,
        turn: 0,
        harness: h,
        process: None,
        command: &step.prepare().command,
        endpoint: true,
        at: now()?,
        end: ctx.deadline,
    };
    let handed = step.entry().handed.then_some(c.generation());
    let asked = ctx
        .presence()
        .ok()
        .and_then(|_| request.no_regression(ctx.scratch, ctx.env, handed).ok())
        .flatten();
    let Some(bundle) = asked else {
        return Ok(Asked::Doubt(lease));
    };
    #[cfg(test)]
    if let Some(run) = hook_read::AFTER_QUIET.take() {
        run();
    }
    let reply = match h {
        Harness::Pi => Reply::PiAnswer {
            generation: c.generation().clone(),
            report: None,
            answer: Answer::Reason(None),
            registration: PiRegistration::Cleared,
        },
        _ => answer(ctx, h, None, None),
    };
    let current = c.clone();
    let check = move |tx: &rusqlite::Transaction<'_>| current.current(tx);
    let settled = if bundle.contact_alone() {
        lease.leave(ctx, bundle, check, reply)
    } else {
        lease.ordinary().silent(ctx, bundle, check, reply)
    };
    settled.map(Asked::Nothing)
}
