use super::{short::Asked, *};
use crate::{
    context,
    delivery::Debt,
    hook_presence::Decision,
    hook_read::Compare,
    hook_registration::{self, Inputs},
    lifecycle::Open,
    took::{self, Part},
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
    let began = Instant::now();
    if edited
        && ctx.history.is_none()
        && let Ok(engine) = ctx.engine()
    {
        took::part(Part::Head, || engine.sync_on_head_move(ctx.deadline));
    } else if event == context::Event::Prompt && ctx.pins.is_some() {
        at_turn(ctx);
    }
    if (edited || event == context::Event::Prompt)
        && ctx.history.is_none()
        && let Ok(engine) = ctx.engine()
    {
        engine.look_for_edits();
    }
    let head = began.elapsed();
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
    if !reader::hears(ctx, harness, edited)? {
        return plain(ctx, step.answer(None, None));
    }
    news(ctx, step, event, edited, head)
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

pub(super) type News = (delivery::Delta, hook_read::Guard);

fn news(
    ctx: &mut Live<'_>,
    step: Step<'_>,
    event: context::Event,
    edited: bool,
    head: Duration,
) -> Result<Reply> {
    let mut path = trace::Path::new(head);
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
    let lease = reserve(ctx)?;
    let (now_edited, mut edited, mut short) = (edited, edited, None);
    if event == context::Event::Tool && ctx.history.is_none() {
        match short::ask(ctx, &step, &mut edited)? {
            Asked::Quiet(quiet) if quiet.waits_for_a_proof(ctx)? => {
                return short::unknown(ctx, step, edited, lease, quiet, path);
            }
            Asked::Quiet(quiet) if !quiet.asks(ctx)? => return quiet.settle(ctx, &step, lease),
            Asked::Quiet(quiet) => short = Some(quiet),
            Asked::Fixes(before) => {
                path.doubt = Some("news of tests");
                ctx.owner.read_again(&ctx.key.identity().worktree_id);
                if let Some(news) = passes(ctx, &step, before, path)? {
                    return settle(ctx, step, lease, news, path);
                }
            }
            Asked::Doubt(doubt) => path.doubt = Some(doubt),
        }
        ctx.owner.read_again(&ctx.key.identity().worktree_id);
        if let Some(quiet) = short {
            // Without an answer there is only a commit, which waits (032-690).
            path.reads += 1;
            let began = Instant::now();
            return match read(ctx, &step, (event, edited), Compare::Soon, path) {
                Ok(news) => {
                    path.doubt = Some("the report of a commit");
                    settle(ctx, step, lease, news, path)
                }
                Err(_) => {
                    let answered = path.engine.is_some_and(|e| e.1);
                    path.doubt = answered.then_some("the report of a commit");
                    quiet.waited(ctx, began.elapsed())?;
                    quiet.settle(ctx, &step, lease)
                }
            };
        }
        // The engine takes the edit of this hook in before it answers, and the
        // record says nothing of it.
        if !now_edited && let Some(news) = short::recorded(ctx, &step, edited, path)? {
            return settle(ctx, step, lease, news, path);
        }
    }
    let compare = if edited {
        Compare::Twice
    } else {
        Compare::After
    };
    let news = reads(ctx, &step, (event, edited), compare, path)?;
    if path.doubt == Some(hook_read::UNREAD) && path.engine.is_none_or(|(_, answered)| !answered) {
        short::owe(ctx)?;
    }
    settle(ctx, step, lease, news, path)
}

/// Of the hook's 1.8 s, after a last comparison that does not end. The vote
/// needs 0.2 s of it (`time_to_vote`), so 0.3 s are left to read what is recorded.
const AFTER_CUT: Duration = Duration::from_millis(500);

/// Again while the results move and there is time. An engine publishes also
/// while its runs are open (032-551).
///
/// The last comparison of a read may not end either. It gets the time of this
/// hook but for `AFTER_CUT`, which is enough to tell what is recorded: the
/// failures, not the passes (032-702). An UNKNOWN has its own rule, see `short`.
pub(super) fn reads(
    ctx: &mut Live<'_>,
    step: &Step<'_>,
    asked: (context::Event, bool),
    compare: Compare,
    path: &mut trace::Path,
) -> Result<News> {
    let end = ctx.deadline;
    let cut = ctx.history.is_none() && compare != Compare::Once;
    let by = end.checked_sub(AFTER_CUT).filter(|_| cut).unwrap_or(end);
    path.end = Some(end);
    loop {
        path.reads += 1;
        let began = Instant::now();
        ctx.deadline = by;
        let news = read(ctx, step, asked, compare, path);
        ctx.deadline = end;
        let mut miss = match news {
            Ok(news) => return Ok(news),
            Err(_) if cut && Instant::now() >= by => {
                return Ok(read(ctx, step, asked, Compare::Never, path)?);
            }
            Err(miss) => miss,
        };
        // The one comparison found a change, or did not end, or the engine had
        // no answer to the last of two. What is recorded is still told, as when
        // a comparison before the read says so (032-691, 032-1044).
        // There is time: `AFTER_CUT` is left at least.
        if path.recorded {
            ctx.recheck()?;
            continue;
        }
        miss.moved &= ctx.history.is_none();
        reread::again(ctx, miss, path.reads, began)?;
    }
}

/// Offers the message, or stores what a hook without one leaves.
pub(super) fn settle(
    ctx: &mut Live<'_>,
    step: Step<'_>,
    lease: Lease<'_>,
    (delta, mut guard): News,
    path: &mut trace::Path,
) -> Result<Reply> {
    path.held = guard.take_held();
    let wait = step
        .needs_policy()
        .then(|| wait_ms(guard.external().policy()))
        .transpose()?;
    let mut prepared = delta.prepared;
    let answer = step.answer(prepared.text, wait);
    let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let generation = c.generation().clone();
    path.told = prepared.vote;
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

/// Only for the hook of an edit, which the engine takes in before it answers,
/// and not in time. None: ask it with all the time of the hook.
///
/// But a hook cannot always say whether the call edited a file: a shell command
/// counts as an edit, and Codex names a read the same. Then nothing has moved,
/// and a fix is not "stale". So it asks the engine about these files first, for
/// as long as its last comparisons took (032-926).
fn passes(
    ctx: &Live<'_>,
    step: &Step<'_>,
    before: i64,
    path: &mut trace::Path,
) -> Result<Option<(delivery::Delta, hook_read::Guard)>> {
    let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    // Of the edit it says nothing, so that stays owed.
    let plan = hook_read::Plan::Told(hook_read::News {
        event: context::Event::Tool,
        edited: false,
        at_revision: None,
        handed: step.entry().handed.then_some(c.generation()),
    });
    let by = Instant::now() + short::soon(ctx)?;
    let mut question = short::question(ctx)?.map(|q| q.until(by));
    let proven = ctx.project_or(
        step.entry().harness,
        step.prepare(),
        hook_read::Mode::Unanswered(ctx.env),
        plan,
        Miss::news,
        |view, _| view.settle_passes(question.as_mut()),
    );
    path.asked(question);
    let Some((delta, guard)) = proven.ok().flatten().filter(|(d, _)| !d.forget_rest) else {
        return Ok(None);
    };
    ctx.recheck()?;
    let id = c.key().identity();
    let consumer = format!("{}\n{}", id.session_id, id.agent_id);
    ctx.engine()?.set_edit(consumer, Some(before));
    Ok(Some((delta, guard)))
}

/// One read of the news. It offers and marks nothing, so it can be made again.
pub(super) fn read(
    ctx: &mut Live<'_>,
    step: &Step<'_>,
    (event, edited): (context::Event, bool),
    compare: Compare,
    path: &mut trace::Path,
) -> std::result::Result<News, Miss> {
    let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    // An engine that lists a large worktree or drives a long catch-up does not
    // answer in time. Then read what is recorded, as without an engine. Decide
    // before the projection, never from its outcome (032-545).
    let (mut owner, mut mode) = (None, hook_read::Mode::History(ctx.env));
    // Only the first read goes without: what contradicts it may last.
    let compare = match compare {
        Compare::After if path.reads > 1 => Compare::Twice,
        compare => compare,
    };
    if compare == Compare::Never || path.recorded {
        mode = hook_read::Mode::Unanswered(ctx.env);
    } else if ctx.history.is_none() {
        let mut live = ctx.bind_owner(unavailable)?;
        let began = Instant::now();
        // Neither a file without tests nor the report of a commit is news to
        // wait for (032-716).
        let waits = path.doubt != Some(hook_read::UNREAD) && compare != Compare::Soon;
        let answers = if compare == Compare::Soon {
            live.answers(began + short::soon(ctx)?, Duration::ZERO, compare, waits)
        } else {
            // `reads` has taken `AFTER_CUT` off already.
            let rest = match compare {
                Compare::Once => RECORDED,
                _ => RECORDED - AFTER_CUT,
            };
            live.answers(ctx.deadline, rest, compare, waits)
        };
        let answers = answers.map_err(Miss::news)?;
        path.engine = Some((began.elapsed(), answers));
        if !answers && compare != Compare::Soon {
            short::waited(ctx)?;
        }
        if answers {
            mode = hook_read::Mode::Fresh(owner.insert(live));
        } else if path.grown || matches!(compare, Compare::Once | Compare::Soon) {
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
    let mut question = None;
    if matches!(mode, hook_read::Mode::Unanswered(_)) {
        // No comparison is left to cut, so the whole time is for what follows.
        ctx.deadline = path.end.unwrap_or(ctx.deadline);
        if event == context::Event::Tool && path.named.is_none() {
            question = short::question(ctx)?;
        }
    }
    let began = Instant::now();
    let read = ctx.project_or(
        step.entry().harness,
        step.prepare(),
        mode,
        plan,
        Miss::news,
        |view, started| {
            let (delta, guard) = view.settle(question.as_mut())?;
            Ok((delta, guard, started))
        },
    );
    path.asked(question);
    path.grown |= owner
        .as_ref()
        .is_some_and(|owner| owner.names_a_grown_file());
    // Beside an edit, or a run that has just ended, the engine can have no
    // answer to the last comparison: another read would meet the same. What is
    // recorded says itself that it is not confirmed (032-1044).
    let no_answer = compare == Compare::Twice
        && !path.grown
        && matches!(&read, Err(miss) if miss.refusal == Refusal::Busy);
    path.recorded = owner
        .as_ref()
        .is_some_and(|owner| no_answer || owner.unproven());
    if let (true, Some((took, answered))) = (path.recorded, &mut path.engine) {
        (*took, *answered) = (began.elapsed(), false);
    }
    let (delta, guard, started) = read?;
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
