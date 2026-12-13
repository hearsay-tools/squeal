use super::*;
use crate::writer;
use squeal_scheduler::Phase;
use squeal_store::StoreKind;

pub(super) fn observe<T>(
    ctx: &Live<'_>,
    harness: Harness,
    prepare: &Prepare,
    mode: Mode<'_>,
    plan: Plan<'_>,
    read: impl FnOnce(hook_read::Step<'_>) -> io::Result<T>,
) -> Result<T> {
    let (consumer, pin) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let req = hook_read::Request {
        pin: consumer,
        turn: pin.turn(),
        harness,
        process: prepare.process.as_ref(),
        at: now()?,
        end: ctx.deadline,
        command: &prepare.command,
        endpoint: ctx.history.is_none(),
    };
    let value = req
        .observe_with(
            ctx.scratch,
            mode,
            || ctx.presence().map(|p| (p, ())),
            plan,
            |s, ()| read(s),
        )
        .map_err(unavailable)??;
    ctx.presence()?;
    Ok(value)
}

pub(super) fn handoff(ctx: &Live<'_>) -> Result<Option<HandoffStamp>> {
    let c = &ctx.pins.as_ref().unwrap().0;
    writer::snapshot(ctx.scratch, StoreKind::Main, |tx| c.handoff_stamp(tx)).map_err(unavailable)
}

// Avoid competing with the fast entry's refresh before handoff. A JS flight
// can delay a refresh until after the group budget: inspect it instead.
pub(super) fn mode<'a>(ctx: &Live<'_>, owner: &'a Owner<'_>) -> Result<Mode<'a>> {
    if handoff(ctx)?.is_none() {
        return Ok(Mode::History(owner.environment()));
    }
    // Inspection demotes every result. Use it only when every required file
    // is actually pending. A settled sibling needs a fresh proof (032-136).
    let evidence = owner.inspect(ctx.deadline).map_err(unavailable)?;
    let mut required = evidence.files.iter().filter(|f| f.required).peekable();
    if required.peek().is_some()
        && required.all(|f| matches!(f.phase, Some(Phase::Queued | Phase::Running(_))))
    {
        Ok(Mode::Pending(owner))
    } else {
        Ok(Mode::Fresh(owner))
    }
}
