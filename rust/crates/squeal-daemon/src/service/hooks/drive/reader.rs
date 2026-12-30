//! 032-900: a subagent that has changed nothing hears nothing after its start
//! message, and nothing holds its end. What it says goes to its parent, and the
//! main agent hears all of it. From its first change on it hears everything,
//! what it missed first: nothing of that was marked as told.
//!
//! `Slot::Reader` exists only while a subagent has changed nothing. Without it
//! today's rules hold: for a main agent, and after any doubt. It counts only
//! while the engine runs that was there at the start: what happened while none
//! watched, or under another version, nobody here knows. A tool that is
//! known to edit ends it at once, and so does a command that is started to go on
//! in the background. A tool that is not known to only read, a
//! command too, ends it when the worktree changed between the start of the call
//! and `SEEN_MS` after its end. Who made the change is not known: beside another
//! agent's edit a reader can hear more than it should, never less.
use super::*;
use crate::{
    consumers::{self, Change, Slot},
    context,
    service::unavailable,
    writer,
};
use rusqlite::Transaction;
use squeal_json::{Value, object};
use squeal_store::StoreKind;

/// The watch of the files records a change this long after it was made.
const SEEN_MS: i64 = 2000;
/// How long a hook waits for that, and the end of a subagent.
const SETTLES: Duration = Duration::from_millis(300);
const ENDS: Duration = Duration::from_millis(1000);

/// The calls that may have changed something, since the first that is open.
#[derive(Clone, Copy)]
struct Calls {
    /// The start of the engine that has watched all of them.
    engine: i64,
    /// The revision before them. None: there are none.
    from: Option<i64>,
    /// The revision before the last calls of any kind. Of hooks that start at
    /// once some are refused, after the one that got through has stored this.
    seen: Option<i64>,
    open: i64,
    /// When the last one ended.
    ended: Option<i64>,
}

impl Calls {
    fn decode(v: &Value) -> Option<Self> {
        Some(Self {
            engine: v["engine"].as_i64()?,
            from: v["from"].as_i64(),
            seen: v["seen"].as_i64(),
            open: v["open"].as_i64().unwrap_or(0),
            ended: v["ended"].as_i64(),
        })
    }
    fn encode(self) -> Value {
        object! {"engine"=>self.engine,"from"=>self.from,"seen"=>self.seen,"open"=>self.open,"ended"=>self.ended}
    }
}

struct Reader {
    calls: Calls,
    changed: bool,
    latest: i64,
}

impl Reader {
    /// None: this agent hears everything. `acted`: a call ends now that may
    /// have changed something.
    fn read(
        tx: &Transaction<'_>,
        c: &consumers::Pin,
        engine: i64,
        acted: bool,
    ) -> rusqlite::Result<Option<Self>> {
        let row = c.read(tx, Slot::Reader)?;
        let Some(mut calls) = row
            .stored()
            .and_then(Calls::decode)
            .filter(|calls| calls.engine == engine)
        else {
            return Ok(None);
        };
        if acted {
            calls.from = calls.from.or(calls.seen);
            calls.ended = None;
        }
        let until = calls.ended.map_or(i64::MAX, |at| at + SEEN_MS);
        let changed = match calls.from {
            Some(from) => context::changed(tx, c, from, until)?,
            None => false,
        };
        let latest: Option<i64> = tx.query_row(
            "SELECT max(number) FROM revisions WHERE worktree_id=?",
            [&c.key().identity().worktree_id],
            |r| r.get(0),
        )?;
        Ok(Some(Self {
            calls,
            changed,
            latest: latest.unwrap_or(0),
        }))
    }
}

/// With the start of the engine that watches it.
fn subagent<'a>(ctx: &'a Live<'_>) -> Option<(&'a consumers::Pin, i64)> {
    let (c, _) = ctx.pins.as_ref()?;
    let engine = ctx.engine_source().ok()?.started;
    (c.key().identity().agent_id != "main").then_some((c, engine))
}

fn load(ctx: &Live<'_>, acted: bool) -> Result<Option<Reader>> {
    let Some((c, engine)) = subagent(ctx) else {
        return Ok(None);
    };
    writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        Reader::read(tx, c, engine, acted)
    })
    .map_err(unavailable)
}

/// Reads and stores in one step: Claude Code starts the hooks of several calls
/// at once, and none may undo what another one stored. `next` gives the calls
/// from here on, or None for an agent that hears everything. The answer: is it
/// still one that hears nothing?
fn step(
    ctx: &Live<'_>,
    acted: bool,
    next: impl Fn(Reader) -> Option<Calls> + Send + 'static,
) -> Result<bool> {
    let Some((c, engine)) = subagent(ctx) else {
        return Ok(false);
    };
    let c = c.clone();
    ctx.fence.check(ctx.deadline)?;
    let at = now()?;
    let kept = ctx.book.beside(ctx.deadline, move |tx| {
        if !c.current(tx)? {
            return Ok(None);
        }
        let Some(reader) = Reader::read(tx, &c, engine, acted)? else {
            return Ok(Some(false));
        };
        let next = next(reader);
        let patch = match next {
            Some(calls) => c.patch(tx, Change::Reader(calls.encode()))?,
            None => c.read(tx, Slot::Reader)?.clear(),
        };
        c.touch(tx, at, false)?;
        Ok(consumers::apply(tx, &[patch])?.then_some(next.is_some()))
    });
    kept.map_err(refusal)?.ok_or(Refusal::Conflict)
}

/// Optional own-edit progress is queued only after the Before path answers.
/// No result, view, receipt or owed transition belongs to this note.
pub(super) fn note_writer(ctx: &Live<'_>, tool: &squeal_json::JsString, h: Harness) {
    let traits = h.traits();
    // Reuse 900's trusted tool classification for main agents too. Unknown
    // tools and shells are conservative writers; known readers need no work.
    if !traits.read_only_tools.iter().any(|name| tool == *name)
        && let Some((c, pin)) = &ctx.pins
        && let Ok(engine) = ctx.engine()
        && let Ok(observed) = engine.last()
    {
        let c = c.clone();
        let before = observed.revision;
        let id = c.key().identity().worktree_id.clone();
        if let Err(error) = ctx.book.note(pin, move |tx| {
            if !c.current(tx)? {
                return Ok(());
            }
            if c.read(tx, Slot::Edits)?.stored().is_some_and(|v| {
                v["write"]
                    .as_array()
                    .is_some_and(|a| a.get(1).is_some_and(Value::is_null))
            }) {
                return Ok(());
            }
            let patch = c.patch(tx, Change::MayWrite(before))?;
            consumers::apply(tx, &[patch]).map(drop)
        }) {
            eprintln!("squeal daemon: progress note for {id}: {error:?}");
        }
    }
}

/// Before a call. A tool that edits does nothing else. `stays`: a command that
/// goes on after the call may write at any time.
pub(super) fn before(
    ctx: &Live<'_>,
    tool: &squeal_json::JsString,
    stays: bool,
    h: Harness,
) -> Result<()> {
    let traits = h.traits();
    let Some(reader) = load(ctx, false)? else {
        return Ok(());
    };
    let edits = stays || traits.edit_tools.iter().any(|name| tool == *name);
    let reads = traits.read_only_tools.iter().any(|name| tool == *name);
    let known = reader.calls.open > 0 || reader.calls.seen == Some(reader.latest);
    if reads && known && !reader.changed {
        return Ok(());
    }
    step(ctx, false, move |r| {
        let mut calls = r.calls;
        if edits || r.changed {
            return None;
        }
        if calls.open == 0 {
            calls.seen = Some(r.latest);
        }
        if !reads {
            if calls.open == 0 {
                (calls.from, calls.ended) = (calls.seen, None);
            }
            calls.open += 1;
        }
        Some(calls)
    })?;
    Ok(())
}

/// After a call or a batch of them, and at a prompt. `acted`: some call was not
/// one that only reads. False: say nothing, all of it stays to be told.
pub(super) fn hears(ctx: &Live<'_>, h: Harness, acted: bool) -> Result<bool> {
    let Some(reader) = load(ctx, acted)? else {
        return Ok(true);
    };
    if acted && !reader.changed {
        settle(ctx, SETTLES, true);
    }
    let at = now()?;
    let kept = step(ctx, acted, move |r| {
        let mut calls = r.calls;
        // Without any hook before the call nobody knows what was there.
        if r.changed || acted && calls.from.is_none() {
            return None;
        }
        if acted {
            // Claude Code has one hook for a batch, the others one for each call.
            calls.open = match h {
                Harness::ClaudeCode => 0,
                _ => (calls.open - 1).max(0),
            };
            calls.ended = (calls.open == 0).then_some(at);
        } else if calls.ended.is_some_and(|ended| ended + SEEN_MS < at) {
            (calls.from, calls.ended) = (None, None);
        }
        Some(calls)
    })?;
    Ok(!kept)
}

/// At its end. After a doubt it is held as before.
pub(super) fn ends_unheard(ctx: &Live<'_>) -> Result<bool> {
    let Some(reader) = load(ctx, false)? else {
        return Ok(false);
    };
    let recent = |ended: i64| now().is_ok_and(|at| ended + SEEN_MS >= at);
    if reader.changed || reader.calls.from.is_none() || !reader.calls.ended.is_none_or(recent) {
        return Ok(!reader.changed);
    }
    Ok(settle(ctx, ENDS, false) && load(ctx, false)?.is_some_and(|r| !r.changed))
}

/// `leave`: a subagent that came back since then stays.
pub(super) fn end(ctx: &mut Live<'_>, leave: crate::consumers::LeaveStamp) -> Result<Reply> {
    let generation = ctx.pins.as_ref().map(|(c, _)| c.generation().clone());
    ctx.end_marked_child(leave)?;
    Ok(Reply::Answer {
        generation,
        report: None,
        answer: squeal_hooks::Answer::Silent,
    })
}

/// Compares the published files with the disk. A difference is recorded soon.
fn settle(ctx: &Live<'_>, time: Duration, acted: bool) -> bool {
    let by = ctx.deadline.min(Instant::now() + time);
    let Ok(engine) = ctx.engine() else {
        return false;
    };
    if engine.fresh(by).is_ok() {
        return true;
    }
    while Instant::now() < by && load(ctx, acted).is_ok_and(|r| r.is_some_and(|r| !r.changed)) {
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}
