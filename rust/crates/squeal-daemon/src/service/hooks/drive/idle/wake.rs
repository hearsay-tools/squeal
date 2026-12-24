use super::*;

#[cfg(test)]
thread_local! {
    static BEFORE_CHECK: std::cell::Cell<Option<Box<dyn FnOnce()>>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
impl Step<'_> {
    pub(in crate::service) fn before_idle_check(run: impl FnOnce() + 'static) {
        assert!(BEFORE_CHECK.replace(Some(Box::new(run))).is_none());
    }
}

pub(super) fn claim(ctx: &mut Live<'_>, mut step: Step<'_>, owner: &Owner<'_>) -> Result<Reply> {
    let lease = step.claim(ctx)?;
    let clock = step.entry().clock;
    let step_handed = step.entry().handed;
    let prepare = step.prepare().clone();
    let Some(State::Idle(machine)) = step.state_mut() else {
        return Err(Refusal::Invalid);
    };
    let mode = if busy(owner, ctx.deadline).map_err(unavailable)? {
        Mode::History(owner.environment())
    } else {
        Mode::Fresh(owner)
    };
    let (outcome, prepared) = read(ctx, &prepare, step_handed, clock, machine, mode)?;
    check_read(&step, &outcome)?;
    match outcome.action {
        IdleAction::Wake(_) => wake(ctx, lease, step.entry().harness, prepared),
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

pub(super) fn read(
    ctx: &Live<'_>,
    prepare: &Prepare,
    handed: bool,
    clock: Clock,
    machine: &mut IdleWait,
    mode: Mode<'_>,
) -> Result<(Observation, delivery::Prepared)> {
    let receipt = pin(ctx)?;
    let news = News {
        event: context::Event::Idle,
        edited: false,
        at_revision: None,
        handed: if handed {
            Some(&receipt.identity().action)
        } else {
            None
        },
    };
    observe(
        ctx,
        receipt.identity().harness,
        prepare,
        mode,
        Plan::Both(news),
        |read| {
            #[cfg(test)]
            if let Some(run) = BEFORE_CHECK.take() {
                run();
            }
            // Fresh can only report Main movement after confirming the engine,
            // policy and consumer. A failed comparison is still a refusal.
            let moved = if receipt.identity().harness == Harness::ClaudeCode
                && matches!(mode, Mode::Fresh(_))
            {
                read.movement()?.is_some()
            } else {
                read.recheck()?;
                false
            };
            let facts = read.facts.expect("Both plan");
            let delta = read.delta.expect("Both plan");
            if !delta.missing.is_empty() || delta.forget_rest {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let observation = Observation {
                // Never feed a torn draft to the retained machine: Wake is
                // terminal. Poll only its original turn and clock instead.
                action: if moved {
                    empty(machine, clock, receipt.turn())
                } else {
                    poll(machine, clock, &facts)
                },
                prior: facts.idle,
                guard: read.guard,
            };
            Ok((observation, delta.prepared))
        },
    )
}

pub(super) fn wake(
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
