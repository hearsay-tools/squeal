//! Ordinary live events. A paired prepare collects an earlier lifecycle
//! result. Only a later prompt or tool can replace an unpaid registration.
mod ordinary;
mod short;
use super::*;
use crate::{delivery, hook_read, service::unavailable, writer};
use squeal_hooks::{Answer, Generation, PiRegistration, ReportId, header};
use squeal_json::{JsString, Value};
use squeal_store::StoreKind;

pub(super) fn run(ctx: &mut Live<'_>, step: Step<'_>) -> Result<Reply> {
    let tool = matches!(
        step.prepare().event,
        Event::PostToolBatch { .. }
            | Event::Boundary { .. }
            | Event::PostToolUse
            | Event::After { .. }
            | Event::PreInvocation { first: false }
    );
    if !tool
        && !matches!(step.prepare().event, Event::Ping)
        && let Some((_, pin)) = &ctx.pins
    {
        ctx.book.end_write(pin, None);
    }
    let reply = run_inner(ctx, step);
    if tool && let Some((_, pin)) = &ctx.pins {
        let revision = ctx
            .engine()
            .ok()
            .and_then(|e| e.last().ok())
            .map(|o| o.revision);
        ctx.book.end_write(pin, revision);
    }
    reply
}

fn run_inner(ctx: &mut Live<'_>, step: Step<'_>) -> Result<Reply> {
    // A kept start or a silent tool batch may never ask the engine a question.
    if ctx.history.is_none() && !matches!(step.prepare().event, Event::Ping) {
        ctx.engine()?.look_if_missed();
    }
    match &step.prepare().event {
        Event::Ping => plain(
            ctx,
            if step.entry().harness == Harness::Pi {
                Answer::Silent
            } else {
                Answer::Pong
            },
        ),
        Event::Start { .. } | Event::SubagentStart { .. } => {
            let kept = step.entry().kept;
            step.paired(ctx, kept)
        }
        Event::Register => step.paired(ctx, false),
        Event::Prompt { interactive: true } | Event::PreInvocation { first: true }
            if step.entry().harness != Harness::OpenCode && step.prepare().generation.is_some() =>
        {
            step.paired(ctx, false)
        }
        _ => ordinary::run(ctx, step),
    }
}

fn plain(ctx: &Live<'_>, answer: Answer) -> Result<Reply> {
    ctx.recheck()?;
    Ok(Reply::Answer {
        generation: ctx.pins.as_ref().map(|(c, _)| c.generation().clone()),
        report: None,
        answer,
    })
}

impl Step<'_> {
    pub(in crate::service) fn paired(self, ctx: &Live<'_>, kept: bool) -> Result<Reply> {
        let p = self.prepare();
        if p.generation.as_ref() != Some(&pin(ctx)?.identity().action) {
            return Err(Refusal::Conflict);
        }
        if kept {
            let (Event::Start { source } | Event::SubagentStart { source }) = &p.event else {
                // A missing-prompt open raced another registration. Never adopt it.
                return Err(Refusal::Conflict);
            };
            let main = ctx.key.identity().agent_id == "main";
            let text = match header::at_start(self.entry().harness, source.as_ref(), main, true) {
                header::Start::Keep => None,
                header::Start::Primer => Some(header::primer(self.entry().harness, &p.command)),
                _ => return Err(Refusal::Conflict),
            };
            return plain(ctx, self.answer(text, None));
        }
        let start = matches!(p.event, Event::Start { .. } | Event::SubagentStart { .. });
        let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
        let short = start && !leaves_time(ctx.deadline, now()?, c.registered_at());
        self.collect(ctx, None, short)
    }

    /// `saved` tells the record as history, without the read that confirms it.
    fn collect(&self, ctx: &Live<'_>, prior: Option<Generation>, saved: bool) -> Result<Reply> {
        if self.entry().handed {
            return Err(Refusal::Conflict);
        }
        let lease = reserve(ctx)?;
        let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
        let presentation = hook_read::Presentation::new(ctx.env).map_err(unavailable)?;
        let display = presentation.display(&self.prepare().command);
        let (mut prepared, wait) = self.present(ctx, c, &display, saved)?;
        let answer = self.answer(prepared.text, wait);
        let generation = c.generation().clone();
        time_to_vote(ctx, &mut prepared.bundle)?;
        lease.offer(ctx, prepared.bundle, |report| match prior {
            Some(prior) => Reply::Renewed {
                prior,
                generation,
                report,
                answer,
            },
            None => response(generation, Some(report), answer, prepared.pi),
        })
    }

    fn present(
        &self,
        ctx: &Live<'_>,
        c: &crate::consumers::Pin,
        display: &header::Display<'_>,
        saved: bool,
    ) -> Result<(delivery::Prepared, Option<f64>)> {
        // History is a separate admission, never a fallback for a lost owner.
        let owner = (ctx.history.is_none() && !saved)
            .then(|| ctx.bind_owner(unavailable))
            .transpose()?;
        let mut seen = None;
        // The comparison after the read is the proof. One before it took as
        // long again, at each start (032-1018). When something did change, the
        // reads that follow compare first: they tell the record if they must.
        if let Some(owner) = &owner {
            match self.read(ctx, c, display, Some((owner, false)), &mut seen) {
                Err(miss) if miss.moved => ctx.recheck()?,
                read => return Ok(read?),
            }
        }
        let mut reads = 0;
        loop {
            reads += 1;
            let began = Instant::now();
            let mut miss = match self.read(
                ctx,
                c,
                display,
                owner.as_ref().map(|o| (o, true)),
                &mut seen,
            ) {
                Ok(read) => return Ok(read),
                Err(miss) => miss,
            };
            miss.moved &= owner.is_some();
            reread::again(ctx, miss, reads, began)?;
        }
    }

    /// One read from a new publication to the last comparison. `seen` keeps
    /// the authority of the read before: another turn or a paid debt ends it.
    /// With an owner: whether to compare its publication before the read too.
    fn read(
        &self,
        ctx: &Live<'_>,
        c: &crate::consumers::Pin,
        display: &header::Display<'_>,
        owner: Option<(&hook_read::Owner<'_>, bool)>,
        seen: &mut Option<delivery::Admission>,
    ) -> std::result::Result<(delivery::Prepared, Option<f64>), Miss> {
        let cut = match owner {
            Some((owner, compare)) => {
                (owner.publication(compare, ctx.deadline)).map_err(unavailable)?
            }
            None => None,
        };
        let process = self.prepare().process.as_ref();
        let mut project = |tx: &rusqlite::Transaction<'_>,
                           inputs: Option<&hook_read::Inputs<'_>>| {
            if let Some(before) = &*seen
                && !before.owed(tx)?
            {
                return Err(rusqlite::Error::QueryReturnedNoRows);
            }
            let (prepared, saved) = delivery::Prepared::registration(
                tx,
                c,
                self.entry().harness,
                display,
                inputs,
                delivery::Budget::Shell(self.prepare()),
            )?;
            *seen = Some(saved);
            Ok(prepared)
        };
        let (prepared, guard, wait) = if let Some(cut) = cut {
            let live = ctx.presence()?;
            let ((result, wait), guard) = cut
                .project(c, now()?, process, live, |tx, i| {
                    let wait = self.needs_policy().then(|| wait_ms(i.external.policy()));
                    Ok((project(tx, Some(&i))?, wait))
                })
                .map_err(Miss::read)?;
            // project already confirmed disk and peers after rendering. Pair
            // the final durable check with the exact debt and saved lines.
            (result, Some(guard), wait.transpose()?)
        } else {
            let result = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| project(tx, None))
                .map_err(unavailable)?;
            let wait = if self.needs_policy() {
                let ext = crate::context::External::acquire(
                    ctx.scratch,
                    ctx.env,
                    now()?,
                    process,
                    ctx.presence()?,
                    squeal_keys::volatile::VtPattern::Node24_21,
                    ctx.deadline,
                )
                .map_err(unavailable)?;
                hook_read::check_policy(ctx.env.root(), ext.policy()).map_err(unavailable)?;
                Some(wait_ms(ext.policy())?)
            } else {
                None
            };
            (result, None, wait)
        };
        let saved = seen.as_ref().ok_or(Refusal::Failed)?;
        let (valid, moved) = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
            let valid = saved.revalidate(tx, display)?
                && match &guard {
                    Some(g) => g.revalidate(tx)?,
                    None => true,
                };
            Ok((valid, !valid && saved.owed(tx)?))
        })
        .map_err(Miss::read)?;
        if !valid {
            let refusal = Refusal::Conflict;
            return Err(Miss { refusal, moved });
        }
        Ok((prepared, wait))
    }

    fn needs_policy(&self) -> bool {
        self.entry().harness == Harness::OpenCode
            && !matches!(self.prepare().event, Event::After { primer: false, .. })
    }

    fn answer(&self, text: Option<JsString>, wait: Option<f64>) -> Answer {
        let primer = || header::primer(self.entry().harness, &self.prepare().command);
        match (&self.prepare().event, self.entry().harness) {
            (Event::Run, _) => Answer::Run {
                primer: Some(primer()),
                news: text,
            },
            (_, Harness::Pi) => Answer::Text(text),
            (Event::Register, _) => Answer::Register {
                registered: true,
                header: text,
                primer: Some(primer()),
                stop_wait_ms: wait,
            },
            (_, Harness::OpenCode) => Answer::Delta {
                text,
                stop_wait_ms: wait,
                primer: self.needs_policy().then(|| Some(primer())),
            },
            _ => text.map_or(Answer::Silent, Answer::Context),
        }
    }
}

/// Whether a start has the time to confirm what its own registration, just
/// stored, has recorded. That reads the same rows again, and takes up to twice
/// as long beside an engine that works. A hook that ends in it tells nothing
/// (032-604); the record is told as history then.
fn leaves_time(end: Instant, at: i64, registered: i64) -> bool {
    let took = Duration::from_millis(at.saturating_sub(registered).max(0) as u64);
    end.saturating_duration_since(Instant::now()) >= took.saturating_mul(2)
}

fn response(
    generation: Generation,
    report: Option<ReportId>,
    answer: Answer,
    pi: Option<PiRegistration>,
) -> Reply {
    match pi {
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
    }
}

fn wait_ms(policy: &squeal_policy::LoadedPolicy) -> Result<f64> {
    match policy.policy.get("stop").ok_or(Refusal::Failed)?["waitMs"] {
        Value::Int(n) => Ok(n as f64),
        Value::Real(n) => Ok(n),
        _ => Err(Refusal::Failed),
    }
}
