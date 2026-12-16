use super::*;
use squeal_json::JsString;

pub(super) struct Hold {
    pub holds: u64,
    pub handoff: u64,
    pub revision: u64,
    pub fallback: JsString,
    pub news: Option<stop_text::Decided>,
    pub guard: hook_read::Guard,
}

fn block(ctx: &Live<'_>, harness: Harness, prepare: &Prepare, text: JsString) -> Result<Reply> {
    let decision = match harness {
        Harness::ClaudeCode | Harness::Codex => Answer::Block(text),
        Harness::Antigravity => Answer::Continue(text),
        _ => return Err(Refusal::TooLarge),
    };
    let reply = answer(
        ctx,
        squeal_hooks::shell::stop_for_wire(harness, &prepare.command, decision),
    );
    checked(&reply)?;
    Ok(reply)
}

pub(super) fn take(
    ctx: &mut Live<'_>,
    mode: Mode<'_>,
    harness: Harness,
    prepare: &Prepare,
    hold: Hold,
    active: impl Fn() -> bool + Send + 'static,
) -> Result<Reply> {
    let Hold {
        holds,
        handoff,
        revision,
        fallback,
        news,
        guard,
    } = hold;
    let fallback = block(ctx, harness, prepare, fallback)?;
    let policy =
        matches!(mode, Mode::RecordedStop(_)).then(|| history::digest(guard.external().policy()));
    let action = Write::TakeHold {
        holds,
        handoff_ms: handoff,
        revision,
    };
    if immediate(ctx, action, move |tx| Ok(guard.revalidate(tx)? && active()))? != Applied::Done {
        return Err(Refusal::Conflict);
    }
    // This turn is already active. Losing the optional news must not erase the
    // decided hold or acknowledge a more recent revision.
    let Some(decided) = news else {
        return Ok(fallback);
    };
    let lease = match reserve(ctx) {
        Ok(lease) => lease,
        Err(Refusal::Busy) => {
            ctx.recheck()?;
            return Ok(fallback);
        }
        Err(err) => return Err(err),
    };
    let news = hook_read::News {
        event: context::Event::Stop,
        edited: false,
        at_revision: Some(revision as i64),
        handed: None,
    };
    let plan = if matches!(mode, Mode::RecordedStop(_)) {
        Plan::Both(news)
    } else {
        Plan::News(news)
    };
    let news = observe(ctx, harness, prepare, mode, plan, |s| {
        history::check_policy(&s, policy)?;
        s.recheck()?;
        Ok((s.delta.unwrap(), s.guard))
    });
    ctx.recheck()?;
    let Ok((delta, guard)) = news else {
        return Ok(fallback);
    };
    if !delta.missing.is_empty() || delta.forget_rest || delta.status.revision != revision as i64 {
        return Ok(fallback);
    }
    let prepared = delta.prepared;
    if prepared.vote {
        let Some(text) = prepared.text.as_ref().filter(|t| !t.is_empty()) else {
            return Ok(fallback);
        };
        let body = decided.finish(Some((delta.status.revision, text)));
        let Ok(reply) = block(ctx, harness, prepare, body) else {
            return Ok(fallback);
        };
        let offer = lease.offer(ctx, prepared.bundle, |id| {
            let Reply::Answer {
                generation, answer, ..
            } = reply
            else {
                unreachable!()
            };
            Reply::Answer {
                generation,
                report: Some(id),
                answer,
            }
        });
        match offer {
            Err(Refusal::TooLarge) => Ok(fallback),
            other => other,
        }
    } else {
        lease.silent(
            ctx,
            prepared.bundle,
            move |tx| guard.revalidate(tx),
            fallback,
        )
    }
}
