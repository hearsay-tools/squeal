use super::*;

/// Until the next look when a run began or ended under this one. The waiter
/// does not come back from a refusal, and the wake would be lost.
pub(super) const LOOK_MS: u32 = 250;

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
    let status = owner.inspect(ctx.deadline).map_err(unavailable)?;
    let unproven = status.refining || !status.ready;
    // With nothing else to run, the end of a second look (032-904) alone is in
    // the way of a whole proof, and only for a moment. The failure stands.
    let looks = status.looks_again && !runs(&status);
    #[cfg(test)]
    {
        let line = format!(
            "claim ready {} refining {} runs {} looks_again {}",
            status.ready,
            status.refining,
            runs(&status),
            status.looks_again
        );
        crate::hook_read::DEFERRED.with_borrow_mut(|v| v.push(line));
    }
    if looks && unproven {
        lease.abandon();
        return step.defer(ctx, LOOK_MS);
    }
    let mode = if unproven || runs(&status) {
        Mode::History(owner.environment())
    } else {
        Mode::Fresh(owner)
    };
    // A look that is thrown away must not end the machine.
    let mut next = machine.clone();
    let looked = read(ctx, &prepare, step_handed, clock, &mut next, mode);
    let (outcome, prepared) = match looked {
        Err(miss) if miss.moved => {
            lease.abandon();
            return step.defer(ctx, LOOK_MS);
        }
        read => read?,
    };
    *machine = next;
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
) -> std::result::Result<(Observation, delivery::Prepared), Miss> {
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
    let looked = ctx.project_or(
        receipt.identity().harness,
        prepare,
        mode,
        Plan::Both(news),
        Miss::read,
        |read, _| {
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
    )?;
    ctx.presence()?;
    Ok(looked)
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
