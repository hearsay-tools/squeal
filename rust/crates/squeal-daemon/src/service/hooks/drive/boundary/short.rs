//! The hook that the store alone can answer: it has nothing to tell (032-577).
use super::ordinary::{News, read, reads, settle};
use super::*;
use crate::{
    context::{self, Doubt},
    hook_read::Compare,
};

pub(super) struct Short {
    quiet: Box<hook_read::Quiet>,
    consumer: String,
    /// The revision before an earlier edit of this consumer that is still open.
    before: Option<i64>,
    /// Whether this hook or an open one follows an edit, and whether this does.
    edited: (bool, bool),
}

pub(super) enum Asked {
    Quiet(Short),
    /// The only news are passes, and the agent has just edited. With the
    /// revision that this edit cannot be in.
    Fixes(i64),
    Doubt(Doubt),
}

/// How long a hook that owes only the report of a commit asks the engine: as
/// long as its last comparisons took and some room, never as long as for news.
pub(super) fn soon(ctx: &Live<'_>) -> Result<Duration> {
    const MOST: Duration = Duration::from_millis(600);
    Ok((ctx.engine()?.comparison() * 2 + LEAST).min(MOST))
}

/// A hook that waited shorter had an answer at once.
const LEAST: Duration = Duration::from_millis(100);

fn consumer(ctx: &Live<'_>) -> Result<String> {
    let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let id = c.key().identity();
    Ok(format!("{}\n{}", id.session_id, id.agent_id))
}
/// Of the hooks that ask for the proof of other news.
fn news_of(ctx: &Live<'_>) -> Result<String> {
    Ok(consumer(ctx)? + "\nnews")
}

/// The hook of an edit that no test reads had no answer of the engine, and the
/// record alone does not say it. So a later hook has to (032-716).
pub(super) fn owe(ctx: &Live<'_>) -> Result<()> {
    let (engine, consumer) = (ctx.engine()?, consumer(ctx)?);
    if engine.edit(&consumer).is_none() {
        // The last revision can have the edit. Then a quiet hook ends it.
        let before = engine.last().map_err(unavailable)?.revision - 1;
        engine.set_edit(consumer, Some(before));
    }
    Ok(())
}

/// What this hook may ask the engine about the files of its message.
pub(super) fn question(ctx: &Live<'_>) -> Result<Option<hook_read::Question>> {
    if ctx.history.is_some() {
        return Ok(None);
    }
    Ok(hook_read::Question::new(ctx.engine()?, &consumer(ctx)?))
}

/// This agent waited in vain a short time ago, and a comparison is still too
/// slow for a hook.
fn in_vain(ctx: &Live<'_>) -> Result<bool> {
    const SLOW: Duration = Duration::from_millis(800);
    let engine = ctx.engine()?;
    Ok(engine.comparison() >= SLOW && engine.paused(&news_of(ctx)?))
}

/// The engine gave no answer in time.
pub(super) fn waited(ctx: &Live<'_>) -> Result<()> {
    ctx.engine()?.pause(news_of(ctx)?);
    Ok(())
}

/// The news as recorded, where asking the engine first would end in the same
/// message (032-625). None where the record alone has none to tell or holds a
/// pass back: then the hook asks, so that no news waits for the pause.
///
/// Also after an earlier edit that is still open, with a yes of the engine or
/// after a wait for it. The ordinary read compares before and after it then,
/// and often had no time for both (032-926).
pub(super) fn recorded(
    ctx: &mut Live<'_>,
    step: &Step<'_>,
    edited: bool,
    path: &mut trace::Path,
) -> Result<Option<News>> {
    let vain = in_vain(ctx)?;
    if !vain && (!edited || question(ctx)?.is_none()) {
        return Ok(None);
    }
    let asked = (context::Event::Tool, edited);
    let news = read(ctx, step, asked, Compare::Never, path).ok();
    let waited = path.named.is_some_and(|(took, yes)| yes || took >= LEAST);
    if !vain && !waited {
        return Ok(None);
    }
    Ok(news.filter(|(delta, guard)| delta.prepared.vote && !guard.holds_back()))
}

/// Any doubt or failure leaves the hook to the ordinary read, which then speaks
/// for an earlier edit of this consumer as well.
pub(super) fn ask(ctx: &Live<'_>, step: &Step<'_>, edited: &mut bool) -> Result<Asked> {
    let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let engine = ctx.engine()?;
    let id = c.key().identity();
    let consumer = format!("{}\n{}", id.session_id, id.agent_id);
    let before = engine.edit(&consumer);
    let now_edited = std::mem::replace(edited, *edited || before.is_some());
    let observed = engine.last().ok();
    let busy = observed.as_ref().is_some_and(|o| o.running || o.pending);
    let progress = observed
        .as_ref()
        .map(|o| (engine.incarnation(), o.edit_seq));
    let p = step.prepare();
    let request = hook_read::Request {
        writing: ctx.book.writer_intent(pin(ctx)?),
        pin: c,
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
        let asked = request.quiet(
            ctx.scratch,
            ctx.env,
            presence,
            (*edited, busy, progress),
            handed,
        );
        asked.ok()
    });
    let short = |quiet| Short {
        quiet,
        consumer,
        before,
        edited: (*edited, now_edited),
    };
    Ok(match asked {
        Some(hook_read::Asked::Quiet(quiet)) => Asked::Quiet(short(quiet)),
        Some(hook_read::Asked::Fixes(revision)) if now_edited => Asked::Fixes(revision),
        Some(hook_read::Asked::Fixes(_)) => Asked::Doubt("news of tests"),
        Some(hook_read::Asked::Doubt(doubt)) => Asked::Doubt(doubt),
        None => Asked::Doubt("a look at the store that failed"),
    })
}

impl Short {
    /// The report of a commit is owed, and nothing else, and no hook of this
    /// agent has waited in vain for it a short time ago. The report stays owed:
    /// other news, a prompt and a Stop have it too (032-716).
    pub fn asks(&self, ctx: &Live<'_>) -> Result<bool> {
        Ok(self.quiet.commit && !ctx.engine()?.paused(&self.for_commit()))
    }

    /// The engine did not prove the report. One that refuses at once costs a
    /// hook nothing, so the next one asks again.
    pub fn waited(&self, ctx: &Live<'_>, took: Duration) -> Result<()> {
        if took >= LEAST {
            ctx.engine()?.pause(self.for_commit());
        }
        Ok(())
    }

    fn for_commit(&self) -> String {
        format!("{}\ncommit", self.consumer)
    }

    /// All that there is to tell became UNKNOWN, and no hook of this agent has
    /// waited in vain for its proof a short time ago.
    pub fn waits_for_a_proof(&self, ctx: &Live<'_>) -> Result<bool> {
        Ok(self.quiet.unknown && !ctx.engine()?.paused(&self.consumer))
    }

    /// Ends the hook. It tells nothing and marks what is told in silence.
    pub fn settle<'a>(
        self,
        ctx: &mut Live<'a>,
        step: &Step<'_>,
        lease: Lease<'a>,
    ) -> Result<Reply> {
        #[cfg(test)]
        if let Some(run) = hook_read::AFTER_QUIET.take() {
            run();
        }
        let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
        let (c, quiet) = (c.clone(), *self.quiet);
        let wait = step
            .needs_policy()
            .then(|| wait_ms(quiet.external.policy()))
            .transpose()?;
        let (edited, now_edited) = self.edited;
        if edited {
            let before = self
                .before
                .filter(|_| !now_edited)
                .unwrap_or(quiet.revision);
            let open = quiet.unlisted || quiet.revision <= before;
            ctx.engine()?
                .set_edit(self.consumer, open.then_some(before));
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
            return Ok(reply());
        }
        settled
    }
}

/// Kept of the hook's 1.8 s for its message and the vote, or for its silent end.
const ROOM: Duration = Duration::from_millis(300);
/// Each hook can wait for that.
const FAST: Duration = Duration::from_millis(200);

/// An UNKNOWN is told only with the proof of the engine and the disk. One hook
/// makes that comparison with all the time that it has. One that fails says
/// nothing, and for a while the next ones do not wait for it again: the
/// UNKNOWN stays news, and any other news asks for itself (032-625). An engine
/// that is not ready, or a run that has just ended, refuses at little cost.
/// Then the next hook asks again.
pub(super) fn unknown<'a>(
    ctx: &mut Live<'a>,
    step: Step<'_>,
    edited: bool,
    lease: Lease<'a>,
    quiet: Short,
    path: &mut trace::Path,
) -> Result<Reply> {
    #[cfg(test)]
    if let Some(run) = hook_read::AFTER_QUIET.take() {
        run();
    }
    ctx.engine()?.pause(quiet.consumer.clone());
    let end = ctx.deadline;
    let by = end.checked_sub(ROOM).unwrap_or(end);
    ctx.deadline = by;
    let asked = (context::Event::Tool, edited);
    let news = reads(ctx, &step, asked, Compare::Once, path);
    ctx.deadline = end;
    match news {
        Ok(mut news) if !news.0.prepared.vote => path.held = news.1.take_held(),
        Ok(news) => {
            ctx.engine()?.unpause(&quiet.consumer);
            return settle(ctx, step, lease, news, path);
        }
        Err(_) => {}
    }
    let engine = ctx.engine()?;
    let unready = matches!(path.engine, Some((took, false)) if took < FAST);
    if unready || Instant::now() < by && engine.comparison() < FAST {
        engine.unpause(&quiet.consumer);
    }
    let why = "no proof of an UNKNOWN in time";
    path.held.get_or_insert(hook_read::Held::unnamed(why));
    quiet.settle(ctx, &step, lease)
}
