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

fn block(ctx: &Live<'_>, harness: Harness, text: JsString) -> Result<Reply> {
    let command = match harness {
        Harness::ClaudeCode => Answer::Block(text),
        Harness::Codex if text.len_utf16() <= 8000 => Answer::Block(text),
        Harness::Antigravity if text.len_utf16() <= 10000 => Answer::Continue(text),
        _ => return Err(Refusal::TooLarge),
    };
    let reply = answer(ctx, command);
    checked(&reply)?;
    Ok(reply)
}

pub(super) fn commit(
    ctx: &mut Live<'_>,
    hold: settlement::observer::Hold,
    guard: hook_read::Guard,
) -> Result<()> {
    let action = Write::TakeHold {
        holds: hold.holds,
        handoff_ms: hold.handoff_ms,
        revision: hold.revision,
    };
    if immediate(ctx, action, move |tx| guard.revalidate(tx))? != Applied::Done {
        return Err(Refusal::Conflict);
    }
    Ok(())
}

pub(super) fn take(
    ctx: &mut Live<'_>,
    mode: Mode<'_>,
    harness: Harness,
    prepare: &Prepare,
    hold: Hold,
    commit: impl FnOnce(&mut Live<'_>, settlement::observer::Hold, hook_read::Guard) -> Result<()>,
) -> Result<Reply> {
    let Hold {
        holds,
        handoff,
        revision,
        fallback,
        news,
        guard,
    } = hold;
    let fallback = block(ctx, harness, fallback)?;
    let policy =
        matches!(mode, Mode::RecordedStop(_)).then(|| observer::digest(guard.external().policy()));
    commit(
        ctx,
        settlement::observer::Hold {
            holds,
            handoff_ms: handoff,
            revision,
        },
        guard,
    )?;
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
        observer::check_policy(&s, policy)?;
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
        let Ok(reply) = block(ctx, harness, body) else {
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
