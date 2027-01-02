//! 032-384 S3: a Pi or OpenCode wait on History. One genuine idle probe on
//! the pinned turn, answered in this call: owed news under its normal
//! report and vote, else null. No park, no Seen, no synthetic timeout.
use super::*;

pub(super) fn wait<'a>(ctx: &mut Live<'a>, step: Step<'a>, timeout_ms: u32) -> Result<Reply> {
    ctx.history_presence()?;
    check_policy(ctx, &step)?;
    let prepare = step.prepare().clone();
    // The waiter's exclusion, as a live wait's first observation.
    let mut step = checkout(ctx, step, timeout_ms)?;
    let clock = step.entry().clock;
    let turn = pin(ctx)?.turn();
    let generation = pin(ctx)?.identity().action.clone();
    if scope(ctx)? == Some(true) {
        let mode = Mode::History(ctx.env);
        let mut observed = probe(ctx, &step, timeout_ms, mode)?;
        let mut lease = None;
        if matches!(observed.action, IdleAction::Wake(_)) {
            let claim = step.claim(ctx)?;
            let mut machine = IdleWait::new(clock.started(), timeout_ms, Some(turn));
            let (confirmed, prepared) = wake::read(
                ctx,
                &prepare,
                step.entry().handed,
                clock,
                &mut machine,
                mode,
            )?;
            check_read(&step, &confirmed)?;
            if matches!(confirmed.action, IdleAction::Wake(_)) {
                return wake::wake(ctx, claim, step.entry().harness, prepared);
            }
            observed = confirmed;
            lease = Some(claim);
        }
        // A witnessed rekey is the same effect a live wait commits.
        if let IdleAction::Pending {
            trim: Some(next), ..
        } = observed.action
        {
            step.win(ctx)?;
            let prior = observed.prior.ok_or(Refusal::Conflict)?;
            trim(ctx, lease, prior, next, observed.guard)?;
        } else if let Some(lease) = lease {
            lease.abandon();
        }
    }
    let reply = Reply::Answer {
        generation: Some(generation),
        report: None,
        answer: Answer::Text(None),
    };
    checked(&reply)?;
    step.finish(ctx)?;
    Ok(reply)
}
