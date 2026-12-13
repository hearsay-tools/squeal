use super::decide::Decision;
use super::*;
use squeal_hooks::ReportId;

// Temporary for 032-250 in isolation. Replace with stop_text::host_answer (032-249).
fn host_answer(harness: Harness, speech: Option<(JsString, bool)>) -> rusqlite::Result<Answer> {
    use Harness::*;
    if let Some((text, _)) = &speech
        && matches!(harness, Codex | Antigravity)
    {
        let blank = [u16::from(b'\n'); 2];
        if text.units().take(2).eq(blank)
            || text
                .units()
                .skip(text.len_utf16().saturating_sub(2))
                .eq(blank)
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
    }
    Ok(match (harness, speech) {
        (OpenCode | Pi, s) => Answer::Report(s.map(|s| s.0)),
        (_, None) => Answer::Silent,
        (ClaudeCode, Some((text, false))) => Answer::Context(text),
        (Antigravity, Some((text, _))) => Answer::Continue(text),
        (_, Some((text, _))) => Answer::Block(text),
    })
}

impl Driver<'_> {
    pub(super) fn reply(
        &self,
        ctx: &Live<'_>,
        speech: Option<(JsString, bool)>,
        report: Option<ReportId>,
    ) -> Result<Reply> {
        let generation = consumer(ctx)?.generation().clone();
        let answer = host_answer(self.step.harness(), speech).map_err(|_| Refusal::TooLarge)?;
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
        let news = held.as_ref().and_then(|p| p.text.as_ref());
        let text = stop_text::fast(&report, d.facts, d.status, d.display, news)
            .map_err(|_| Refusal::Failed)?;
        let speech = Some((text, !report.reasons.is_empty()));
        let holds = d.facts.view(None).holds;
        let stamp = self.state.leaving_at;
        if let Some(prepared) = held {
            let bundle = prepared.bundle;
            let bundle = if report.unregister {
                d.depart(ctx, bundle, stamp.ok_or(Refusal::Conflict)?)?
            } else if report.count_hold || report.clear_leaving {
                writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
                    if report.count_hold {
                        bundle.count_at_stop(tx, holds, |tx| d.guard.revalidate(tx))
                    } else {
                        bundle.clear_marked_at_stop(
                            tx,
                            stamp.ok_or(rusqlite::Error::InvalidQuery)?,
                            |tx| d.guard.revalidate(tx),
                        )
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
                    d.guard.revalidate(tx)
                })?
                .done()?;
        } else if report.clear_leaving {
            let stamp = stamp.ok_or(Refusal::Conflict)?;
            let c = consumer(ctx)?.clone();
            lease
                .immediate(ctx, Write::Leaving(None), move |tx| {
                    Ok(stamp.current(tx, &c)? && d.guard.revalidate(tx)?)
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
        bundle: settlement::Bundle,
        speech: Option<(JsString, bool)>,
    ) -> Result<Next> {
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
