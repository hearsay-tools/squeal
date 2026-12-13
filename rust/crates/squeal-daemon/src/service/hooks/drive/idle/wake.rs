use super::*;

pub(super) fn claim(ctx: &mut Live<'_>, mut step: Step<'_>, owner: &Owner<'_>) -> Result<Reply> {
    let lease = step.claim(ctx)?;
    let clock = step.clock();
    let news = News {
        event: context::Event::Idle,
        edited: false,
        at_revision: None,
        handed: if step.handed() {
            Some(&pin(ctx)?.identity().action)
        } else {
            None
        },
    };
    let prepare = step.prepare().clone();
    let Some(State::Idle(machine)) = step.state_mut() else {
        return Err(Refusal::Invalid);
    };
    let mode = if busy(owner, ctx.deadline)? {
        Mode::History(owner.environment())
    } else {
        Mode::Fresh(owner)
    };
    let (outcome, delta) = observe(ctx, &prepare, mode, Plan::Both(news), |read| {
        read.recheck()?;
        let facts = read.facts.expect("Both plan");
        let delta = read.delta.expect("Both plan");
        if !delta.missing.is_empty() || delta.forget_rest {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok((poll(machine, clock, &facts), delta))
    })?;
    match outcome {
        IdleAction::Wake(_) => wake(ctx, lease, step.harness(), delta.prepared),
        IdleAction::Pending { wait, .. } => {
            // Wake disappeared under reservation. Recheck trim with pending
            // lanes on the next step, not with the delivery's history view.
            lease.abandon();
            step.defer(ctx, wait.retry_ms)
        }
        IdleAction::TouchSeen => {
            lease.abandon();
            timeout(ctx, step)
        }
        IdleAction::Silent => Err(Refusal::Conflict),
    }
}

fn wake(
    ctx: &Live<'_>,
    lease: Lease<'_>,
    harness: Harness,
    prepared: delivery::Prepared,
) -> Result<Reply> {
    let generation = pin(ctx)?.identity().action.clone();
    let text = prepared
        .text
        .filter(|t| !t.is_empty() && prepared.vote)
        .ok_or(Refusal::Unavailable)?;
    let answer = if harness == Harness::ClaudeCode {
        Answer::Wake(text)
    } else {
        Answer::Text(Some(text))
    };
    lease.offer(ctx, prepared.bundle, |id| match prepared.pi {
        Some(registration) => Reply::PiAnswer {
            generation,
            report: Some(id),
            answer,
            registration,
        },
        None => Reply::Answer {
            generation: Some(generation),
            report: Some(id),
            answer,
        },
    })
}
