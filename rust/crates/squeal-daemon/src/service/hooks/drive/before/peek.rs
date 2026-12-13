use super::*;
use crate::{context, hook_read};
use squeal_hooks::before::{self, Consumer, Decision, Immediate, Peek};
use squeal_policy::{POLICY_FILE, load_policy};
use std::io;

pub(super) fn edit(
    ctx: &mut Live<'_>,
    step: &Step<'_>,
    lease: Lease<'_>,
    allow: Reply,
) -> Result<Reply> {
    // An edit does not depend on resolving the tool cwd or reading a package manifest.
    let root = ctx.env.root();
    match root.join(POLICY_FILE).symlink_metadata() {
        Ok(m) if m.is_file() && m.len() <= 1 << 20 => (),
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        _ => return Err(Refusal::Unavailable),
    }
    let policy = load_policy(root);
    let h = step.harness();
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
    // Choose once at admission. A failed live read never falls back to history.
    let owner = ctx.history.is_none().then(|| bind(ctx)).transpose()?;
    let mode = match &owner {
        Some(owner) => hook_read::Mode::Fresh(owner),
        None => hook_read::Mode::History(ctx.env),
    };
    let (c, pin) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let request = hook_read::Request {
        pin: c,
        turn: pin.turn(),
        harness: h,
        endpoint: owner.is_some(),
        process: p.process.as_ref(),
        command: &p.command,
        at: now()?,
        end: ctx.deadline,
    };
    let news = hook_read::News {
        event: context::Event::Peek,
        edited: false,
        at_revision: None,
        handed: step.handed().then_some(c.generation()),
    };
    let (delta, guard) = request
        .observe_with(
            ctx.scratch,
            mode,
            || ctx.presence().map(|p| (p, ())),
            hook_read::Plan::News(news),
            |read, ()| {
                if read.guard.external().policy() != &policy {
                    return Err(io::Error::other("edit policy changed"));
                }
                read.recheck()?;
                Ok((read.delta.ok_or(io::ErrorKind::InvalidData)?, read.guard))
            },
        )
        .map_err(unavailable)??;
    if !delta.missing.is_empty() || delta.forget_rest {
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
            answer: Answer::Reason(reason),
            registration,
        },
        None => answer(ctx, h, reason, report),
    };
    if prepared.vote {
        // A recovery between display and vote belongs to the next boundary.
        lease.offer(ctx, prepared.bundle, |id| reply(Some(id)))
    } else {
        let allow = reply(None);
        lease.silent(ctx, prepared.bundle, move |tx| guard.revalidate(tx), allow)
    }
}
