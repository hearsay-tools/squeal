use super::*;
use crate::{
    context,
    delivery::Debt,
    hook_presence::Decision,
    hook_registration::{self, Inputs},
    lifecycle::Open,
};
use squeal_hooks::{Lifecycle, Origin};

pub(super) fn run(ctx: &mut Live<'_>, step: Step<'_>) -> Result<Reply> {
    let p = step.prepare();
    let harness = step.entry().harness;
    let (event, edited) = match &p.event {
        Event::Prompt { interactive: false } if ctx.pins.is_none() => {
            return plain(ctx, Answer::Silent);
        }
        Event::Prompt { .. } | Event::PreInvocation { first: true } | Event::Run => {
            (context::Event::Prompt, false)
        }
        Event::PostToolBatch { edited } | Event::Boundary { edited, .. } => {
            (context::Event::Tool, *edited)
        }
        Event::PostToolUse | Event::PreInvocation { first: false } => (context::Event::Tool, true),
        Event::After { tool, .. } => (
            context::Event::Tool,
            !harness
                .traits()
                .read_only_tools
                .iter()
                .any(|name| tool == *name),
        ),
        _ => return Err(Refusal::Invalid),
    };
    if edited
        && ctx.history.is_none()
        && let Ok(engine) = ctx.engine()
    {
        engine.sync_on_head_move(ctx.deadline);
    }
    if let Some(history) = &ctx.history {
        // Existing prompts never ensure. Tools and missing interactive prompts
        // only reach history after a suppressed launch. A newly eligible root
        // is not a confirmed skip, and a fresh beat cannot supply a down view.
        match history.decision() {
            Decision::Stopped { .. } => {}
            Decision::Open if event == context::Event::Prompt && ctx.pins.is_some() => {}
            _ => return Err(Refusal::Unavailable),
        }
    }
    let Some((c, _)) = &ctx.pins else {
        // Pi Run supplies the primer separately, unlike an unprimed batch.
        let primed = matches!(p.event, Event::Run | Event::Boundary { primed: true, .. });
        let id = ctx.key.identity();
        let hook = Hook {
            harness,
            session: id.session_id.as_str().into(),
            agent: id.agent_id.as_str().into(),
            action: Lifecycle::Open {
                process: p.process.clone(),
                origin: Origin::InTurn { primed },
            },
        };
        open(ctx, &step, Open::Request(&hook))?;
        return step.collect(ctx, None, false);
    };
    let c = c.clone();
    let handed = step.entry().handed.then(|| c.generation().clone());
    // This is a branch probe, not the view to be offered. Reset must be
    // able to supersede an outstanding report. Recheck debt in its writer.
    let debt = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        delivery::debt(tx, &c, harness, handed.as_ref())
    })
    .map_err(unavailable)?;
    let saved = debt == Debt::Repeat && untold(ctx, &step, &c)?;
    if debt == Debt::Repeat && !saved {
        let renewable = matches!(
            (harness, &p.event),
            (Harness::Pi, Event::Run | Event::Boundary { .. })
                | (
                    Harness::OpenCode,
                    Event::Prompt { interactive: true } | Event::After { .. }
                )
        );
        if p.generation.is_some() && !renewable {
            return Err(Refusal::Conflict);
        }
        // Repeat rechecks this exact generation and still-owed bit under
        // lifecycle exclusion. A paid or replaced pin is a lost decision.
        open(ctx, &step, Open::Repeat(&c))?;
        return step.collect(ctx, p.generation.clone(), false);
    }
    if event == context::Event::Prompt {
        let applied = immediate(ctx, settlement::Action::ResetPrompt, move |tx| {
            Ok(delivery::debt(tx, &c, harness, handed.as_ref())? == debt)
        })?;
        if applied != Applied::Done {
            return Err(Refusal::Conflict);
        }
    }
    if saved {
        return step.collect(ctx, None, true);
    }
    news(ctx, step, event, edited)
}

/// How old a saved registration may be when a later hook tells it.
const UNTOLD_MS: i64 = 5 * 60 * 1000;

/// A registration that committed after its own hook had gone. No hook showed
/// it, so tell what it saved. Opening again costs the same time again, and a
/// large store then never tells it (032-545). What changed since is news.
/// A shim that names a generation expects a renewal, never this answer.
fn untold(ctx: &Live<'_>, step: &Step<'_>, c: &crate::consumers::Pin) -> Result<bool> {
    let p = step.prepare();
    if ctx.history.is_some()
        || p.generation.is_some()
        || !(0..UNTOLD_MS).contains(&(now()? - c.registered_at()))
        || ctx.book.offered(pin(ctx)?).map_err(refusal)?
    {
        return Ok(false);
    }
    // Without its complete record it is opened again.
    writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        Ok(delivery::saved(tx, c, &p.command))
    })
    .map_err(unavailable)
}

fn open(ctx: &mut Live<'_>, step: &Step<'_>, op: Open<'_>) -> Result<()> {
    let inputs = Inputs {
        scratch: ctx.scratch,
        env: ctx.env,
        presence: ctx.presence()?,
    };
    let opened = hook_registration::open_guarded(
        ctx.owner,
        &mut ctx.fence,
        op,
        step.entry().harness,
        step.prepare().process.as_ref(),
        now()?,
        inputs,
        ctx.history.as_ref(),
        ctx.deadline,
    )?
    .ok_or(Refusal::Conflict)?;
    if opened.kept {
        return Err(Refusal::Conflict);
    }
    ctx.adopt(opened.consumer)
}

/// What a hook keeps of its 1.8 s to read the recorded results. The read of
/// 46,000 checks takes 0.95 s on a loaded host.
const RECORDED: Duration = Duration::from_millis(1200);

fn news(ctx: &mut Live<'_>, step: Step<'_>, event: context::Event, edited: bool) -> Result<Reply> {
    let mut path = trace::Path::new();
    let reply = tell(ctx, step, event, edited, &mut path);
    path.log(ctx, &reply);
    reply
}

fn tell(
    ctx: &mut Live<'_>,
    step: Step<'_>,
    event: context::Event,
    edited: bool,
    path: &mut trace::Path,
) -> Result<Reply> {
    let mut lease = reserve(ctx)?;
    let mut edited = edited;
    if event == context::Event::Tool && ctx.history.is_none() {
        lease = match quiet(ctx, &step, &mut edited, lease)? {
            Asked::Nothing(reply) => return Ok(reply),
            Asked::Doubt(lease) => lease,
        };
    }
    // An engine publishes also while its runs are open (032-551).
    let (delta, mut guard) = loop {
        path.reads += 1;
        let began = Instant::now();
        let mut miss = match read(ctx, &step, (event, edited), path) {
            Ok(news) => break news,
            Err(miss) => miss,
        };
        miss.moved &= ctx.history.is_none();
        reread::again(ctx, miss, path.reads, began)?;
    };
    path.held = guard.take_held();
    let wait = step
        .needs_policy()
        .then(|| wait_ms(guard.external().policy()))
        .transpose()?;
    let mut prepared = delta.prepared;
    let answer = step.answer(prepared.text, wait);
    let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let generation = c.generation().clone();
    if prepared.vote {
        time_to_vote(ctx, &mut prepared.bundle)?;
        lease.offer(ctx, prepared.bundle, |report| {
            response(generation, Some(report), answer, prepared.pi)
        })
    } else {
        let reply = || response(generation.clone(), None, answer.clone(), prepared.pi);
        let check = move |tx: &rusqlite::Transaction<'_>| guard.revalidate(tx);
        let begins = prepared.bundle.beginning();
        let settled = lease
            .ordinary()
            .silent(ctx, prepared.bundle, check, reply());
        if ctx.history.is_none() && matches!(settled, Err(Refusal::Conflict)) {
            // The engine published since this read. Nothing was to be told and
            // nothing counts as told: the next hook reads again.
            ctx.recheck()?;
            let why = "the results changed before the end of the hook";
            path.held.get_or_insert(hook_read::Held::unnamed(why));
            // But the agent works again. Say so, or the session stays idle and
            // the waiter of the ended turn still speaks for it.
            if let Some(turn) = begins {
                let stored = reserve(ctx)
                    .and_then(|lease| lease.ordinary().silent(ctx, turn, |_| Ok(true), reply()));
                match stored {
                    Err(Refusal::Conflict) => {}
                    other => return other,
                }
            }
            return Ok(reply());
        }
        settled
    }
}

enum Asked<'a> {
    Nothing(Reply),
    Doubt(Lease<'a>),
}

/// Ends the hook when the store has nothing to tell it (032-577). Any doubt or
/// failure leaves it to the ordinary read, which then speaks for an earlier
/// edit of this consumer as well.
fn quiet<'a>(
    ctx: &mut Live<'a>,
    step: &Step<'_>,
    edited: &mut bool,
    lease: Lease<'a>,
) -> Result<Asked<'a>> {
    let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let c = c.clone();
    let engine = ctx.engine()?;
    let id = c.key().identity();
    let consumer = format!("{}\n{}", id.session_id, id.agent_id);
    let before = engine.edit(&consumer);
    let now_edited = std::mem::replace(edited, *edited || before.is_some());
    let busy = engine.last().is_ok_and(|o| o.running || o.pending);
    let p = step.prepare();
    let request = hook_read::Request {
        pin: &c,
        turn: 0,
        harness: step.entry().harness,
        process: p.process.as_ref(),
        command: &p.command,
        endpoint: true,
        at: now()?,
        end: ctx.deadline,
    };
    let handed = step.entry().handed.then_some(c.generation());
    let asked = ctx.presence().ok().and_then(|presence| {
        let asked = request.quiet(ctx.scratch, ctx.env, presence, (*edited, busy), handed);
        asked.ok().flatten()
    });
    let Some(quiet) = asked else {
        return Ok(Asked::Doubt(lease));
    };
    #[cfg(test)]
    if let Some(run) = hook_read::AFTER_QUIET.take() {
        run();
    }
    let wait = step
        .needs_policy()
        .then(|| wait_ms(quiet.external.policy()))
        .transpose()?;
    if *edited {
        let before = before.filter(|_| !now_edited).unwrap_or(quiet.revision);
        let open = quiet.unlisted || quiet.revision <= before;
        engine.set_edit(consumer, open.then_some(before));
    }
    let answer = step.answer(None, wait);
    let reply = || response(c.generation().clone(), None, answer.clone(), quiet.pi);
    let current = c.clone();
    let check = move |tx: &rusqlite::Transaction<'_>| current.current(tx);
    let settled = if quiet.bundle.contact_alone() {
        lease.leave(ctx, quiet.bundle, check, reply())
    } else {
        lease.ordinary().silent(ctx, quiet.bundle, check, reply())
    };
    if quiet.cold && !quiet.unlisted {
        crate::test_news::cache::decode_beside(ctx.scratch, &c);
    }
    if matches!(settled, Err(Refusal::Conflict)) {
        ctx.recheck()?;
        return Ok(Asked::Nothing(reply()));
    }
    settled.map(Asked::Nothing)
}

/// One read of the news. It offers and marks nothing, so it can be made again.
fn read(
    ctx: &Live<'_>,
    step: &Step<'_>,
    (event, edited): (context::Event, bool),
    path: &mut trace::Path,
) -> std::result::Result<(delivery::Delta, hook_read::Guard), Miss> {
    let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    // An engine that lists a large worktree or drives a long catch-up does not
    // answer in time. Then read what is recorded, as without an engine. Decide
    // before the projection, never from its outcome (032-545).
    let (mut owner, mut mode) = (None, hook_read::Mode::History(ctx.env));
    if ctx.history.is_none() {
        let mut live = ctx.bind_owner(unavailable)?;
        let began = Instant::now();
        let answers = live
            .answers(ctx.deadline, RECORDED, !edited)
            .map_err(Miss::news)?;
        path.engine = Some((began.elapsed(), answers));
        if answers {
            mode = hook_read::Mode::Fresh(owner.insert(live));
        } else if path.reads > 1 {
            return Err(Refusal::Unavailable.into());
        } else {
            mode = hook_read::Mode::Unanswered(ctx.env);
        }
    }
    let plan = hook_read::Plan::Told(hook_read::News {
        event,
        edited,
        at_revision: None,
        handed: step.entry().handed.then_some(c.generation()),
    });
    let (delta, guard, started) = ctx.project_or(
        step.entry().harness,
        step.prepare(),
        mode,
        plan,
        Miss::news,
        |view, started| {
            let (delta, guard) = view.settle()?;
            Ok((delta, guard, started))
        },
    )?;
    // A heartbeat may advance, but the same scanned engine must remain
    // live. Live has no rest marker. Missing sides carry no patch and
    // can only accompany independent spoken news, or an unanswered read.
    if owner.is_some() {
        let current = ctx.presence()?;
        if current.started != started || !current.scanned {
            return Err(Refusal::Unavailable.into());
        }
    } else {
        ctx.recheck()?;
    }
    let unanswered = owner.is_none() && ctx.history.is_none();
    if delta.forget_rest
        || (!delta.missing.is_empty() && delta.prepared.text.is_none() && !unanswered)
    {
        return Err(Refusal::Unavailable.into());
    }
    Ok((delta, guard))
}
