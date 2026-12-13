//! Ordinary live events. A paired prepare collects an earlier lifecycle
//! result. Only a later prompt or tool can replace an unpaid registration.
mod ordinary;
use super::*;
use crate::{delivery, hook_read, hook_view, service::unavailable, writer};
use squeal_hooks::{Answer, Generation, PiRegistration, ReportId, header};
use squeal_json::{JsString, Value};
use squeal_store::StoreKind;

pub(super) fn run(ctx: &mut Live<'_>, step: Step<'_>) -> Result<Reply> {
    match &step.prepare().event {
        Event::Ping => plain(
            ctx,
            if step.harness() == Harness::Pi {
                Answer::Silent
            } else {
                Answer::Pong
            },
        ),
        Event::Start { source } | Event::SubagentStart { source } => {
            // Temporary until paired Prepare carries the exact Opened.kept.
            // Preserve a possibly retained view and its outstanding header.
            let kept = ctx.key.identity().agent_id == "main"
                && matches!(
                    source.as_ref().and_then(JsString::as_str),
                    Some("compact" | "reload")
                );
            step.paired(ctx, kept)
        }
        Event::Register => step.paired(ctx, false),
        Event::Prompt { interactive: true } | Event::PreInvocation { first: true }
            if step.harness() != Harness::OpenCode && step.prepare().generation.is_some() =>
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
            let text = match header::at_start(self.harness(), source.as_ref(), main, true) {
                header::Start::Keep => None,
                header::Start::Primer => Some(header::primer(self.harness(), &p.command)),
                _ => return Err(Refusal::Conflict),
            };
            return plain(ctx, self.answer(text, None));
        }
        self.collect(ctx, None)
    }

    fn collect(&self, ctx: &Live<'_>, prior: Option<Generation>) -> Result<Reply> {
        if self.handed() {
            return Err(Refusal::Conflict);
        }
        let lease = reserve(ctx)?;
        let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
        let presentation = hook_read::Presentation::new(ctx.env).map_err(unavailable)?;
        let display = presentation.display(&self.prepare().command);
        let prepared = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
            delivery::registration(tx, c, self.harness(), &display)
        })
        .map_err(unavailable)?;
        // Registration is historical. Only the OpenCode policy field is live.
        let wait = if self.needs_policy() {
            let owner = owner(ctx)?;
            let ext = owner
                .external(
                    now()?,
                    self.prepare().process.as_ref(),
                    ctx.presence()?,
                    ctx.deadline,
                )
                .map_err(unavailable)?;
            hook_view::check_policy(ctx.env.root(), ext.policy()).map_err(unavailable)?;
            Some(wait_ms(ext.policy())?)
        } else {
            None
        };
        let answer = self.answer(prepared.text, wait);
        let generation = c.generation().clone();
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

    fn needs_policy(&self) -> bool {
        self.harness() == Harness::OpenCode
            && !matches!(self.prepare().event, Event::After { primer: false, .. })
    }

    fn answer(&self, text: Option<JsString>, wait: Option<f64>) -> Answer {
        let primer = || header::primer(self.harness(), &self.prepare().command);
        match (&self.prepare().event, self.harness()) {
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

fn owner<'a>(ctx: &Live<'a>) -> Result<hook_view::Owner<'a>> {
    hook_view::Owner::bind(
        ctx.scratch,
        ctx.handle,
        ctx.settings,
        ctx.handle.incarnation(),
    )
    .map_err(unavailable)
}
