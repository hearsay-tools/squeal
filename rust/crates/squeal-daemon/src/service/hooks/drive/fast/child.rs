//! A new Stop always writes a mark. Only a separate, verified prelude can
//! supply one. Neither a timestamp nor the latest stored nonce identifies it.
use super::*;

pub(super) fn mark(ctx: &mut Live<'_>) -> Result<LeaveStamp> {
    ctx.recheck()?;
    let (c, p) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let (next, stamp) = ctx
        .book
        .mark_leaving(p, c, now()?, ctx.deadline, |_| Ok(true))?;
    ctx.advance(next)?;
    Ok(stamp)
}

impl Live<'_> {
    /// A distinct admission after the Leave prelude. The caller must compare
    /// generation, harness and durable turn under exclusion with the local pin.
    pub(in crate::service) fn fast_after_leave(
        &mut self,
        mut step: Step<'_>,
        stamp: LeaveStamp,
    ) -> Result<Reply> {
        if step.state_mut().is_some()
            || !matches!(
                step.prepare().event,
                Event::SubagentStop { fork: false, .. }
            )
        {
            return Err(Refusal::Invalid);
        }
        self.recheck()?;
        self.book.quiescent(pin(self)?).map_err(refusal)?;
        if reader::ends_unheard(self)? {
            self.engine()?.look_if_missed();
            return reader::end(self, stamp);
        }
        drive_step(
            self,
            step,
            None,
            Some(stamp),
            #[cfg(test)]
            Probe::default(),
        )
    }
}
