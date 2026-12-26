//! 032-900: a subagent that has changed nothing hears nothing after its start
//! message, and nothing holds its end. What it says goes to its parent, and the
//! main agent hears all of it. From its first change on it hears everything,
//! what it missed first: nothing of that was marked as told.
//!
//! `Slot::Reader` exists only while a subagent has changed nothing. Without it
//! today's rules hold: for a main agent, and after any doubt. A tool that is
//! known to edit ends it at once. A tool that is not known to only read, a
//! command too, ends it when the worktree changed between the start of the call
//! and `SEEN_MS` after its end. Who made the change is not known: beside another
//! agent's edit a reader can hear more than it should, never less.
use super::*;
use crate::{consumers::Slot, context, service::unavailable, writer};
use rusqlite::OptionalExtension;
use squeal_json::{Value, object};
use squeal_store::StoreKind;

/// The watch of the files records a change this long after it was made.
const SEEN_MS: i64 = 2000;
/// How long a hook waits for that, and the end of a subagent.
const SETTLES: Duration = Duration::from_millis(300);
const ENDS: Duration = Duration::from_millis(1000);

/// The calls that may have changed something, since the first that is open.
#[derive(Clone, Copy, Default)]
struct Calls {
    /// The revision before them. None: there are none.
    from: Option<i64>,
    open: i64,
    /// When the last one ended.
    ended: Option<i64>,
}

impl Calls {
    fn decode(v: &Value) -> Self {
        Self {
            from: v["from"].as_i64(),
            open: v["open"].as_i64().unwrap_or(0),
            ended: v["ended"].as_i64(),
        }
    }
    fn encode(self) -> Value {
        match self.from {
            None => squeal_json::Object::new().into(),
            Some(from) => object! {"from"=>from,"open"=>self.open,"ended"=>self.ended},
        }
    }
}

struct Reader {
    calls: Calls,
    changed: bool,
    revision: i64,
}

/// None: this agent hears everything.
fn load(ctx: &Live<'_>) -> Result<Option<Reader>> {
    let Some((c, _)) = &ctx.pins else {
        return Ok(None);
    };
    if c.key().identity().agent_id == "main" {
        return Ok(None);
    }
    writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        let Some(calls) = c.read(tx, Slot::Reader)?.stored().map(Calls::decode) else {
            return Ok(None);
        };
        let until = calls.ended.map_or(i64::MAX, |at| at + SEEN_MS);
        let changed = match calls.from {
            Some(from) => context::changed(tx, c, from, until)?,
            None => false,
        };
        let revision = tx
            .query_row(
                "SELECT max(number) FROM revisions WHERE worktree_id=?",
                [&c.key().identity().worktree_id],
                |r| r.get::<_, Option<i64>>(0),
            )
            .optional()?;
        Ok(Some(Reader {
            calls,
            changed,
            revision: revision.flatten().unwrap_or(0),
        }))
    })
    .map_err(unavailable)
}

fn store(ctx: &mut Live<'_>, calls: Option<Calls>) -> Result<()> {
    let action = settlement::Action::Reader {
        at: now()?,
        next: calls.map(Calls::encode),
    };
    match reserve(ctx)?.immediate(ctx, action, |_| Ok(true))? {
        Applied::Done => Ok(()),
        Applied::Moved => Err(Refusal::Conflict),
    }
}

/// Before a call. `edits`: the tool does nothing else.
pub(super) fn before(ctx: &mut Live<'_>, tool: &squeal_json::JsString, h: Harness) -> Result<()> {
    let Some(Reader {
        mut calls,
        changed,
        revision,
    }) = load(ctx)?
    else {
        return Ok(());
    };
    let traits = h.traits();
    if changed || traits.edit_tools.iter().any(|name| tool == *name) {
        return store(ctx, None);
    }
    if traits.read_only_tools.iter().any(|name| tool == *name) {
        return Ok(());
    }
    if calls.open == 0 {
        calls = Calls {
            from: Some(revision),
            ..Calls::default()
        };
    }
    calls.open += 1;
    store(ctx, Some(calls))
}

/// After a call or a batch of them, and at a prompt. `acted`: some call was not
/// one that only reads. False: say nothing, all of it stays to be told.
pub(super) fn hears(ctx: &mut Live<'_>, h: Harness, acted: bool) -> Result<bool> {
    let Some(mut reader) = load(ctx)? else {
        return Ok(true);
    };
    if acted && !reader.changed {
        settle(ctx, SETTLES);
        reader = load(ctx)?.ok_or(Refusal::Conflict)?;
    }
    let mut calls = reader.calls;
    // Without a daemon nobody sees a change, and without the hook before the
    // call nobody knows what was there.
    if reader.changed || acted && (ctx.history.is_some() || calls.from.is_none()) {
        store(ctx, None)?;
        return Ok(true);
    }
    let at = now()?;
    if acted {
        // Claude Code has one hook for a batch, the others one for each call.
        calls.open = match h {
            Harness::ClaudeCode => 0,
            _ => (calls.open - 1).max(0),
        };
        calls.ended = (calls.open == 0).then_some(at);
    } else if calls.ended.is_some_and(|ended| ended + SEEN_MS < at) {
        calls = Calls::default();
    }
    store(ctx, Some(calls))?;
    Ok(false)
}

/// At its end. After a doubt it is held as before.
pub(super) fn ends_unheard(ctx: &Live<'_>) -> Result<bool> {
    let Some(reader) = load(ctx)? else {
        return Ok(false);
    };
    let recent = |ended: i64| now().is_ok_and(|at| ended + SEEN_MS >= at);
    if reader.changed || reader.calls.from.is_none() || !reader.calls.ended.is_none_or(recent) {
        return Ok(!reader.changed);
    }
    Ok(settle(ctx, ENDS) && load(ctx)?.is_some_and(|r| !r.changed))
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
fn settle(ctx: &Live<'_>, time: Duration) -> bool {
    let by = ctx.deadline.min(Instant::now() + time);
    let Ok(engine) = ctx.engine() else {
        return false;
    };
    if engine.fresh(by).is_ok() {
        return true;
    }
    while Instant::now() < by && load(ctx).is_ok_and(|r| r.is_some_and(|r| !r.changed)) {
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}
