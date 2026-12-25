//! The hook that the store alone can answer: it has nothing to tell (032-577).
use super::*;
use crate::context::Doubt;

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
    const ROOM: Duration = Duration::from_millis(100);
    const MOST: Duration = Duration::from_millis(600);
    Ok((ctx.engine()?.comparison() * 2 + ROOM).min(MOST))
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
    let busy = engine.last().is_ok_and(|o| o.running || o.pending);
    let p = step.prepare();
    let request = hook_read::Request {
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
        let asked = request.quiet(ctx.scratch, ctx.env, presence, (*edited, busy), handed);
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
    /// The report of a commit is owed, and nothing else.
    pub fn commit(&self) -> bool {
        self.quiet.commit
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
