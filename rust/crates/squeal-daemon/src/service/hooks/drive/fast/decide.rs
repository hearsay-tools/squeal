use super::*;

impl Driver<'_> {
    pub(super) fn decide(
        &mut self,
        ctx: &mut Live<'_>,
        lease: Option<Lease<'_>>,
        mut cut: hook_read::Step<'_>,
    ) -> Result<Next> {
        let facts = cut.facts.as_mut().ok_or(Refusal::Failed)?;
        let at = self.step.clock().now();
        let mut held = None;
        if let Some(delta) = cut.delta {
            // Live presence has no resting mark. Never lose that housekeeping
            // if a new presence source starts supplying one.
            if !delta.missing.is_empty() || delta.forget_rest {
                return Err(Refusal::Unavailable);
            }
            let prepared = delta.prepared;
            self.pi = prepared.pi;
            if prepared.text.is_none() {
                let mut bundle = prepared.bundle;
                if prepared.vote {
                    if !self.step.handed() {
                        return Err(Refusal::Conflict);
                    }
                    self.debt = Some(
                        writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                            bundle.split_registration(tx)
                        })
                        .map_err(unavailable)?,
                    );
                }
                let mut v = facts.view(self.step.clean_head().flatten());
                v.turn = self.turn;
                if v.idle
                    && matches!(
                        self.state
                            .machine
                            .clone()
                            .poll(at, &v, &facts.required(), &facts.fast),
                        FastAction::End(_)
                    )
                {
                    bundle = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                        bundle.stay_idle_at_stop(tx)
                    })
                    .map_err(unavailable)?;
                }
                let reply = self.reply(ctx, None, None)?;
                let c = consumer(ctx)?.clone();
                let mark = self.state.leaving_at;
                lease.ok_or(Refusal::Conflict)?.silent(
                    ctx,
                    bundle,
                    move |tx| {
                        Ok(cut.guard.revalidate(tx)?
                            && match mark {
                                Some(stamp) => stamp.current(tx, &c)?,
                                None => true,
                            })
                    },
                    reply,
                )?;
                // A null plan has already advanced its own priors. Do not reuse
                // their guards or deliver a later delta on a guarded End miss.
                return Ok(Next::Again(Phase::Decide));
            }
            facts.fast.news = true;
            held = Some(prepared);
            cut.status = delta.status;
        }
        facts.fast.registration_failures = self.state.registration.is_some();
        let mut view = facts.view(self.step.clean_head().flatten());
        view.turn = self.turn;
        let action = self
            .state
            .machine
            .poll(at, &view, &facts.required(), &facts.fast);
        let decision = Decision {
            guard: cut.guard,
            status: &cut.status,
            display: cut.display,
            facts,
        };
        match action {
            FastAction::Cancelled => Err(Refusal::Conflict),
            FastAction::Pending(p) => Ok(Next::Pending(p.retry_ms)),
            FastAction::ReadTree { by_ms } => Ok(Next::Tree(by_ms)),
            FastAction::PrepareNews { register } => {
                if register {
                    self.step.win(ctx)?;
                }
                Ok(Next::Again(if register {
                    Phase::Decide
                } else {
                    Phase::News
                }))
            }
            FastAction::Speak(report) => {
                self.speak(ctx, lease.ok_or(Refusal::Conflict)?, decision, report, held)
            }
            FastAction::Unregister => {
                let lease = lease.ok_or(Refusal::Conflict)?;
                let stamp = self.state.leaving_at.ok_or(Refusal::Conflict)?;
                if let Some(prepared) = held {
                    // Codex suppresses a departing child's nonblocking text,
                    // not the receipt. The successful empty write still votes.
                    let bundle = decision.depart(ctx, prepared.bundle, stamp)?;
                    return self.offer(ctx, lease, bundle, None);
                }
                decision.check_child(ctx, stamp)?;
                lease.abandon();
                let reply = self.reply(ctx, None, None)?;
                ctx.end_marked_child(stamp)?;
                Ok(Next::Done(reply))
            }
            FastAction::End(end) => self.end(ctx, lease.ok_or(Refusal::Conflict)?, decision, end),
        }
    }

    fn end(
        &mut self,
        ctx: &mut Live<'_>,
        lease: Lease<'_>,
        d: Decision<'_>,
        end: stop::End,
    ) -> Result<Next> {
        let handoff = end.handoff.then(|| self.step.clock().now());
        let idle = d.facts.end_turn(false, handoff);
        let action = Write::End {
            idle,
            at_revision: end.at_revision,
        };
        let reply = self.reply(ctx, None, None)?;
        checked(&reply)?;
        #[cfg(test)]
        if let Some(before_end) = self.probe.before_end {
            before_end(ctx, end.at_revision.expect("expected guarded End"));
        }
        let guard = d.guard;
        match lease.immediate(ctx, action, move |tx| guard.revalidate(tx))? {
            Applied::Done => {
                if end.nudge {
                    ctx.recheck()?;
                    // Best effort, like the shell path: the periodic lane
                    // recheck remains responsible if this nudge times out.
                    if ctx.engine()?.nudge_pending(ctx.deadline).is_err() {
                        ctx.recheck()?;
                    }
                }
                self.finish(ctx, reply)
            }
            Applied::Moved => {
                let Some(report) = end.moved() else {
                    return Ok(Next::Again(Phase::Decide));
                };
                let text = stop_text::fast(&report, d.facts, d.status, d.display, None)
                    .map_err(|_| Refusal::Failed)?;
                let reply = self.reply(ctx, Some((text, true)), None)?;
                checked(&reply)?;
                if report.count_hold {
                    // A third miss is about churn, not the current checks. The
                    // old revision guard *must* fail. Fence the original budget
                    // and waiting record under the same generation and turn.
                    let holds = d.facts.view(None).holds;
                    let recorded = d.facts.fast.recorded;
                    let harness = self.step.harness();
                    let c = consumer(ctx)?.clone();
                    immediate(ctx, Write::CountHold { holds }, move |tx| {
                        Ok(c.read(tx, Slot::StopWait)?.waits(harness) == recorded)
                    })?
                    .done()?;
                }
                self.finish(ctx, reply)
            }
        }
    }
}

pub(super) struct Decision<'a> {
    pub guard: hook_read::Guard,
    pub facts: &'a stop_facts::Facts<'a>,
    pub status: &'a context::Status,
    pub display: &'a squeal_hooks::header::Display<'a>,
}
impl Decision<'_> {
    pub(super) fn depart(
        &self,
        ctx: &Live<'_>,
        bundle: settlement::Bundle,
        stamp: LeaveStamp,
    ) -> Result<settlement::Bundle> {
        writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
            bundle.end_marked_child_after_acceptance(tx, stamp, |tx| self.guard.revalidate(tx))
        })
        .map_err(unavailable)
    }

    fn check_child(&self, ctx: &Live<'_>, stamp: LeaveStamp) -> Result<()> {
        let c = consumer(ctx)?;
        if writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
            Ok(self.guard.revalidate(tx)? && stamp.current(tx, c)?)
        })
        .map_err(unavailable)?
        {
            Ok(())
        } else {
            Err(Refusal::Conflict)
        }
    }
}
