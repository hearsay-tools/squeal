use super::decide::Decision;
use super::*;
use squeal_hooks::ReportId;

impl Driver<'_> {
    pub(super) fn reply(
        &self,
        ctx: &Live<'_>,
        speech: Option<(JsString, bool)>,
        report: Option<ReportId>,
    ) -> Result<Reply> {
        let generation = consumer(ctx)?.generation().clone();
        let answer = match (self.step.harness(), speech) {
            (Harness::OpenCode | Harness::Pi, s) => Answer::Report(s.map(|s| s.0)),
            (_, None) => Answer::Silent,
            (Harness::ClaudeCode, Some((text, false))) => Answer::Context(text),
            (Harness::Antigravity, Some((text, _))) => Answer::Continue(text),
            (_, Some((text, _))) => Answer::Block(text),
        };
        Ok(match self.pi {
            Some(registration) => Reply::PiAnswer {
                generation,
                report,
                answer,
                registration,
            },
            None => Reply::Answer {
                generation: Some(generation),
                report,
                answer,
            },
        })
    }

    pub(super) fn speak(
        &mut self,
        ctx: &mut Live<'_>,
        lease: Lease<'_>,
        d: Decision<'_>,
        report: stop::Report<'_>,
        held: Option<delivery::Prepared>,
    ) -> Result<Next> {
        let news = held
            .as_ref()
            .and_then(|p| p.text.as_ref())
            .or(self.state.registration.as_ref());
        let text = stop_text::fast(&report, d.facts, d.status, d.display, news)
            .map_err(|_| Refusal::Failed)?;
        let speech = Some((text, !report.reasons.is_empty()));
        let holds = d.facts.view(None).holds;
        let guard = d.guard;
        let at = self.state.leaving_at;
        if let Some(prepared) = held {
            let bundle = prepared.bundle;
            let bundle = if report.count_hold || report.clear_leaving {
                writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                    if report.count_hold {
                        bundle.count_at_stop(tx, holds, |tx| guard.revalidate(tx))
                    } else {
                        bundle.clear_at_stop(tx, at.ok_or(rusqlite::Error::InvalidQuery)?, |tx| {
                            guard.revalidate(tx)
                        })
                    }
                })
                .map_err(unavailable)?
            } else {
                bundle
            };
            return self.offer(ctx, lease, bundle, speech);
        }
        let reply = self.reply(ctx, speech, None)?;
        checked(&reply)?;
        if report.count_hold {
            lease
                .immediate(ctx, Write::CountHold { holds }, move |tx| {
                    guard.revalidate(tx)
                })?
                .done()?;
        } else if report.clear_leaving {
            let c = consumer(ctx)?.clone();
            lease
                .immediate(ctx, Write::Leaving(None), move |tx| {
                    Ok(at.is_some() && leaving(&c, tx)? == at && guard.revalidate(tx)?)
                })?
                .done()?;
        } else {
            lease.abandon();
        }
        self.finish(ctx, reply)
    }

    pub(super) fn offer(
        &self,
        ctx: &Live<'_>,
        lease: Lease<'_>,
        mut bundle: settlement::Bundle,
        speech: Option<(JsString, bool)>,
    ) -> Result<Next> {
        let c = consumer(ctx)?;
        if let Some(at) = self.state.leaving_at
            && speech.as_ref().is_none_or(|s| !s.1)
        {
            let prior = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                if leaving(c, tx)? != Some(at) {
                    return Err(rusqlite::Error::InvalidQuery);
                }
                Ok(c.read(tx, Slot::Leaving)?.guard())
            })
            .map_err(unavailable)?;
            bundle.patches.push(prior);
            bundle = bundle.end_child_after_acceptance();
        }
        let reply = self.reply(ctx, speech, None)?;
        Ok(Next::Done(
            lease.offer(ctx, bundle, |id| attach(reply, id))?,
        ))
    }

    pub(super) fn finish(&mut self, ctx: &Live<'_>, reply: Reply) -> Result<Next> {
        let Some(debt) = self.debt.take() else {
            return Ok(Next::Done(reply));
        };
        Ok(Next::Done(
            reserve(ctx)?.offer(ctx, debt, |id| attach(reply, id))?,
        ))
    }
}
fn attach(mut reply: Reply, id: ReportId) -> Reply {
    match &mut reply {
        Reply::Answer { report, .. } | Reply::PiAnswer { report, .. } => *report = Some(id),
        _ => unreachable!(),
    }
    reply
}
