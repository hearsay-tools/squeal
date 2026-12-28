//! One ordinary entry, not a retry. The per-consumer tombstone spans the
//! writer waits, never the clone's lifecycle or requester exclusion.
use super::*;
use crate::{
    receipts::{Ordinary, Saved},
    socket::native::Prior,
};
use squeal_hooks::Event;

fn ordinary(hook: &Hook, prior: Option<&Prior>) -> bool {
    if matches!(prior, Some(Prior::Paired | Prior::Missing)) {
        return false;
    }
    let Action::Prepare(p) = &hook.action else {
        return false;
    };
    match p.event {
        Event::Prompt { interactive: true } | Event::PreInvocation { first: true } => {
            p.generation.is_none() || hook.harness == Harness::OpenCode
        }
        Event::Before { .. }
        | Event::PostToolBatch { .. }
        | Event::PostToolUse
        | Event::Prompt { interactive: false }
        | Event::PreInvocation { first: false }
        | Event::Run
        | Event::Boundary { .. }
        | Event::After { .. } => true,
        _ => false,
    }
}

enum Entry<R> {
    Ready(Option<Pins>, u64),
    Recover(R),
}

impl Service {
    pub(super) fn live_pins(
        &self,
        engine: &Engine,
        key: &Key,
        hook: &Hook,
        prior: Option<&Prior>,
        end: Instant,
    ) -> Result<(Option<Pins>, u64)> {
        let mut fence = LiveFence::new(self, Some(engine), hook.harness);
        fence.background = matches!(hook.action, Action::Poll(_));
        let changes = || engine.changes.now(key);
        let entry = self.lifecycle.live_requester(end, || {
            #[cfg(test)]
            if let Some(probe) = crate::lifecycle::PIN_ENTER.take() {
                probe();
            }
            fence.check(end)?;
            let Some(c) = requester(&self.scratch, key, hook, true, end)? else {
                return Ok(Entry::Ready(None, changes()));
            };
            let pin = if ordinary(hook, prior) {
                engine.live()?;
                let who = identity(&engine.book, &c, hook.harness)?;
                match engine.book.ordinary(&engine.route, who).map_err(refusal)? {
                    Ordinary::Bound(pin) => pin,
                    Ordinary::Lost(candidate) => {
                        let saved = self.saved_turn(&c, hook, prior)?;
                        let claim = candidate.isolate(saved, end).map_err(refusal)?;
                        return Ok(Entry::Recover((c, claim)));
                    }
                }
            } else {
                engine.bind(&c, hook.harness)?
            };
            Ok(Entry::Ready(Some((c, pin)), changes()))
        })?;
        let (c, claim) = match entry {
            Entry::Ready(pins, epoch) => return Ok((pins, epoch)),
            Entry::Recover(recover) => recover,
        };
        let drained = claim.drain(end).map_err(refusal)?;
        self.validate(&engine.settings)?;
        self.lifecycle.live_requester(end, || {
            fence.check(end)?;
            let current = self.saved_turn(&c, hook, prior)?;
            fence.check(end)?;
            let pin = drained.restore(current, end).map_err(refusal)?;
            Ok((Some((c, pin)), changes()))
        })
    }

    fn saved_turn(&self, c: &consumers::Pin, hook: &Hook, prior: Option<&Prior>) -> Result<Saved> {
        let (stamp, turn) = writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
            let stamp = consumers::preflight(tx, c.key(), Some(c), hook.harness)?;
            Ok((stamp, c.turn(tx)?))
        })
        .map_err(unavailable)?;
        let stamp = stamp.ok_or(Refusal::Conflict)?;
        // A stamped direct entry can omit Prepare.generation. Never replace
        // the client's original prior. Admit still compares it independently.
        if turn.idle.is_some()
            || matches!(prior, Some(Prior::Expected(expected)) if *expected != stamp)
        {
            return Err(Refusal::Conflict);
        }
        Ok(Saved {
            registered_at: c.registered_at(),
            epoch: stamp.turn,
            holds: turn.holds,
        })
    }
}
