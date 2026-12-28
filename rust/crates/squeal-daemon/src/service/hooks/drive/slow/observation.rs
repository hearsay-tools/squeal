use super::*;
use crate::writer;
use squeal_scheduler::Phase;
use squeal_store::StoreKind;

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
    if unlisted(ctx)? {
        return Ok(Mode::RecordedStop(owner.environment()));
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
