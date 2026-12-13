use super::*;
use squeal_json::JsString;

pub(super) struct Hold {
    pub holds: u64,
    pub handoff: u64,
    pub revision: u64,
    pub fresh: bool,
    pub decided: stop_text::Decided,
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

pub(super) fn take(
    ctx: &mut Live<'_>,
    owner: &Owner<'_>,
    harness: Harness,
    prepare: &Prepare,
    hold: Hold,
) -> Result<Reply> {
    let Hold {
        holds,
        handoff,
        revision,
        fresh,
        decided,
        guard,
    } = hold;
    let action = Write::TakeHold {
        holds,
        handoff_ms: handoff,
        revision,
    };
    if immediate(ctx, action, move |tx| guard.revalidate(tx))? != Applied::Done {
        return Err(Refusal::Conflict);
    }
    // This turn is already active. Losing the optional news must not erase the
    // decided hold or acknowledge a more recent revision.
    if !fresh {
        return block(ctx, harness, decided.finish(None));
    }
    let lease = reserve(ctx)?;
    let plan = Plan::News(hook_read::News {
        event: context::Event::Stop,
        edited: false,
        at_revision: Some(revision as i64),
        handed: None,
    });
    let news = observe(ctx, harness, prepare, Mode::Fresh(owner), plan, |s| {
        s.recheck()?;
        Ok((s.delta.unwrap(), s.guard))
    });
    ctx.recheck()?;
    let Ok((delta, guard)) = news else {
        return block(ctx, harness, decided.finish(None));
    };
    if !delta.missing.is_empty() || delta.forget_rest {
        return block(ctx, harness, decided.finish(None));
    }
    let prepared = delta.prepared;
    let body = prepared.text.as_ref().map(|t| (delta.status.revision, t));
    let reply = block(ctx, harness, decided.finish(body))?;
    if prepared.vote {
        lease.offer(ctx, prepared.bundle, |id| {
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
        })
    } else {
        lease.silent(ctx, prepared.bundle, move |tx| guard.revalidate(tx), reply)
    }
}
