//! Immediate main-store effects and their conditional fast Stop counterparts.
mod fast;

use super::{Error, Held, Pin, Result, await_result, matches};
use crate::{
    consumers::{self, Change, Idle, LeaveStamp, Slot, TurnStamp},
    receipts::{Authority, Reservation},
    socket::native::Stamp,
};
use rusqlite::Transaction;
use squeal_hooks::{
    Harness,
    stop::{self, Saved, Take},
};
use std::time::Instant;

pub enum Action {
    /// Reset before paid prompt delivery. Hearing remains conditional on handoff.
    ResetPrompt,
    Prompt,
    Resume,
    Leaving(Option<i64>),
    RecordWait,
    End {
        idle: stop::Idle,
        at_revision: Option<u64>,
    },
    Trim {
        prior: stop::Idle,
        next: stop::Idle,
    },
    Seen(i64),
    CountHold {
        holds: u64,
    },
    TakeHold {
        holds: u64,
        handoff_ms: u64,
        revision: u64,
    },
    Deny {
        revision: i64,
        resume: bool,
    },
}

/// Preserve an absent per-file key (legacy), distinct from a recorded null.
pub fn idle(v: &Idle) -> Result<stop::Idle> {
    let keys = v
        .keys
        .iter()
        .flatten()
        .map(|(k, v)| (k, v))
        .collect::<std::collections::BTreeMap<_, _>>();
    let number = |n: i64| u64::try_from(n).map_err(|_| Error::Stale);
    Ok(stop::Idle {
        owed: v
            .files
            .iter()
            .map(|f| {
                (
                    f.clone(),
                    keys.get(f)
                        .map_or(Saved::Legacy, |k| Saved::Key((*k).clone())),
                )
            })
            .collect(),
        revision: v.revision.map(number).transpose()?,
        new_test_files: v.new_files,
        handoff_ms: v.handoff_at.map(number).transpose()?,
    })
}

fn stored(v: &stop::Idle, with_keys: bool) -> rusqlite::Result<Idle> {
    let number = |n: u64| i64::try_from(n).map_err(|_| rusqlite::Error::InvalidQuery);
    Ok(Idle {
        files: v.owed.keys().cloned().collect(),
        new_files: v.new_test_files,
        keys: with_keys.then(|| {
            v.owed
                .iter()
                .filter_map(|(id, k)| match k {
                    Saved::Legacy => None,
                    Saved::Key(key) => Some((id.clone(), key.clone())),
                })
                .collect()
        }),
        revision: v.revision.map(number).transpose()?,
        handoff_at: v.handoff_ms.map(number).transpose()?,
    })
}

pub(super) enum Effect {
    Retained,
    Advanced,
    Marked(LeaveStamp),
}

impl<P> Authority<Held, P> {
    /// Capture `turn` in the local prelude snapshot. RecordWait does not
    /// rotate it, so a successful guarded commit confirms that exact stamp.
    pub fn record_wait_stamped(
        &self,
        pin: &Pin,
        turn: &TurnStamp,
        by: Instant,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
    ) -> Result<(Pin, Stamp)> {
        let c = turn.consumer();
        if c.key().identity().agent_id != "main" {
            return Err(Error::Stale);
        }
        let harness = pin.identity().harness;
        let prior = turn.clone();
        let next = self.immediate(pin, c, Action::RecordWait, by, move |tx| {
            Ok(prior.current(tx)? && prior.consumer().harness(tx)? == harness && check(tx)?)
        })?;
        Ok((next, turn.stamp(None)))
    }

    /// Return the unchanged, checked turn and only the mark produced by
    /// this committed job. A later read could already name another Stop.
    pub fn mark_leaving_stamped(
        &self,
        pin: &Pin,
        turn: &TurnStamp,
        at: i64,
        by: Instant,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
    ) -> Result<(Pin, Stamp)> {
        let prior = turn.clone();
        let (next, mark) = self.mark_leaving(pin, turn.consumer(), at, by, move |tx| {
            Ok(prior.current(tx)? && check(tx)?)
        })?;
        Ok((next, turn.stamp(Some(mark))))
    }

    /// Real child Stop prelude. Only the committed Main job can identify this
    /// leave. A later snapshot may already show a different mark at `at`.
    pub fn mark_leaving(
        &self,
        pin: &Pin,
        c: &consumers::Pin,
        at: i64,
        by: Instant,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
    ) -> Result<(Pin, LeaveStamp)> {
        if c.key().identity().agent_id == "main" {
            return Err(Error::Stale);
        }
        let (pin, effect) = self.act(pin, None, c, Action::Leaving(Some(at)), by, check)?;
        match effect {
            Effect::Marked(stamp) => Ok((pin, stamp)),
            _ => Err(Error::Stale),
        }
    }

    /// `check` is a read-only transaction-local proof, including all policy,
    /// hold-budget and currentness facts not captured in the action itself.
    pub fn immediate(
        &self,
        pin: &Pin,
        c: &consumers::Pin,
        action: Action,
        by: Instant,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
    ) -> Result<Pin> {
        self.act(pin, None, c, action, by, check)
            .map(|(pin, _)| pin)
    }

    /// Transfer a preparing lease straight to a guarded action, e.g. a
    /// recognized test denial or a waiter's terminal trim, without a gap.
    pub fn immediate_reserved(
        &self,
        lease: Reservation,
        c: &consumers::Pin,
        action: Action,
        by: Instant,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
    ) -> Result<Pin> {
        self.act(lease.pin(), Some(&lease), c, action, by, check)
            .map(|(pin, _)| pin)
    }

    fn act(
        &self,
        pin: &Pin,
        lease: Option<&Reservation>,
        c: &consumers::Pin,
        action: Action,
        by: Instant,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
    ) -> Result<(Pin, Effect)> {
        if !matches(pin, self.worktree(), c) {
            return Err(Error::Stale);
        }
        let alongside = matches!(
            action,
            Action::RecordWait
                | Action::ResetPrompt
                | Action::Prompt
                | Action::Leaving(_)
                | Action::CountHold { .. }
        );
        let submission = self.writing(pin, lease, alongside, by)?;
        let c = c.clone();
        let harness = pin.identity().harness;
        let prior = c.clone();
        let action = std::sync::Arc::new(action);
        let (proof, touched) = (action.clone(), action.clone());
        let session = c.key().identity().session_id.clone();
        let ticket = submission.main(
            move || match *touched {
                Action::Seen(_) => crate::writer::Effect::Settlement,
                Action::End { .. } => crate::writer::Effect::TurnEnded(session.clone()),
                // The slots of one consumer. The results that hooks have read
                // stay, of this worktree and of all others (032-706).
                _ => crate::writer::Effect::no_result(),
            },
            move |tx| proof.check(tx, &prior, &check),
            move |tx| action.commit(tx, &c, harness),
        );
        let result = ticket
            .map_err(Error::from)
            .and_then(|t| await_result(t, submission.deadline()))
            .and_then(|r| r);
        if matches!(result, Err(Error::Ambiguous)) {
            return Err(Error::Ambiguous);
        }
        let next = submission.finish(matches!(result, Ok(Effect::Advanced)))?;
        result.map(|effect| (next, effect))
    }
}

impl Action {
    /// Before receipt enrollment, in the same Main job as open and decision.
    /// A miss must roll back the registration, not retry on a newer pin.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn at_open(
        self,
        tx: &Transaction<'_>,
        c: &consumers::Pin,
        harness: Harness,
    ) -> rusqlite::Result<()> {
        if matches!(self, Self::End { .. } | Self::CountHold { .. })
            && self.check(tx, c, |_| Ok(true))?.is_none()
            && matches!(self.commit(tx, c, harness)?, Ok(Effect::Retained))
        {
            Ok(())
        } else {
            Err(rusqlite::Error::InvalidQuery)
        }
    }

    fn check(
        &self,
        tx: &Transaction<'_>,
        c: &consumers::Pin,
        check: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<bool>,
    ) -> rusqlite::Result<Option<Result<Effect>>> {
        if !c.current(tx)? {
            return Ok(Some(Err(Error::Stale)));
        }
        if let Some(expected) = self.revision() {
            let current: i64 = tx.query_row(
                "SELECT coalesce(max(number),0) FROM revisions WHERE worktree_id=?",
                [&c.key().identity().worktree_id],
                |r| r.get(0),
            )?;
            if current != expected {
                return Ok(Some(Err(if matches!(self, Action::End { .. }) {
                    Error::Moved
                } else {
                    Error::Stale
                })));
            }
        }
        if !check(tx)? {
            return Ok(Some(Err(Error::Stale)));
        }
        // An active Resume keeps holds and cannot rotate. Prove both patches
        // write nothing in the writer's read-only guard, so the next Post can
        // still use this epoch. Even an active turn may need normalization.
        if !matches!(self, Self::Resume) {
            return Ok(None);
        }
        let turn = c.turn(tx)?;
        if turn.idle.is_some() {
            return Ok(None);
        }
        let patches = [
            c.read(tx, Slot::Leaving)?.clear(),
            c.patch(tx, Change::Turn(turn))?,
        ];
        for patch in &patches {
            let (_, _, prior, next) = patch.retained();
            if prior != next {
                return Ok(None);
            }
        }
        Ok(Some(if consumers::apply(tx, &patches)? {
            Ok(Effect::Retained)
        } else {
            Err(Error::Stale)
        }))
    }

    fn commit(
        &self,
        tx: &Transaction<'_>,
        c: &consumers::Pin,
        harness: Harness,
    ) -> rusqlite::Result<Result<Effect>> {
        let result = self.apply(tx, c, harness)?;
        if matches!(result, Ok(Effect::Advanced)) {
            c.advance_turn(tx)?;
        }
        Ok(result)
    }

    fn revision(&self) -> Option<i64> {
        match self {
            Self::Deny { revision, .. } => Some(*revision),
            Self::End { at_revision, .. } => at_revision.map(|r| r as i64),
            Self::TakeHold { revision, .. } => Some(*revision as i64),
            _ => None,
        }
    }
    fn apply(
        &self,
        tx: &Transaction<'_>,
        c: &consumers::Pin,
        harness: Harness,
    ) -> rusqlite::Result<Result<Effect>> {
        let mut patches = vec![];
        let mut turn = c.turn(tx)?;
        let was_idle = turn.idle.is_some();
        let mut take = None;
        let mut write_turn = false;
        let clear = || Ok::<_, rusqlite::Error>(c.read(tx, Slot::Leaving)?.clear());
        match self {
            Self::ResetPrompt => {
                write_turn = turn.holds != 0;
                turn.holds = 0;
            }
            Self::Prompt => take = Some(Take::Prompt),
            Self::Resume => take = Some(Take::Resume),
            Self::Leaving(Some(at)) => {
                if c.harness(tx)? != harness {
                    return Ok(Err(Error::Stale));
                }
                return Ok(Ok(Effect::Marked(c.mark_leaving(tx, *at)?)));
            }
            Self::Leaving(None) => patches.push(clear()?),
            Self::RecordWait => patches.push(c.patch(tx, Change::StopWait(harness))?),
            Self::Seen(at) => {
                return Ok(if c.touch(tx, *at, false)? {
                    Ok(Effect::Retained)
                } else {
                    Err(Error::Stale)
                });
            }
            Self::End { idle, at_revision } => {
                if at_revision.is_some() && *at_revision != idle.revision {
                    return Ok(Err(Error::Stale));
                }
                patches.push(c.end_turn(
                    tx,
                    consumers::Turn {
                        idle: Some(stored(idle, true)?),
                        holds: turn.holds,
                    },
                )?);
            }
            Self::Trim { prior, next } => {
                let Some(before) = &turn.idle else {
                    return Ok(Err(Error::Stale));
                };
                if idle(before).as_ref() != Ok(prior)
                    || next.revision != prior.revision
                    || next.handoff_ms != prior.handoff_ms
                    || next.new_test_files != prior.new_test_files
                    || !next.owed.iter().all(|(k, v)| prior.owed.get(k) == Some(v))
                {
                    return Ok(Err(Error::Stale));
                }
                turn.idle = Some(stored(next, before.keys.is_some())?);
                write_turn = true;
            }
            Self::CountHold { holds } => {
                if turn.holds as u64 != *holds {
                    return Ok(Err(Error::Stale));
                }
                turn.holds = increment(*holds)?;
                write_turn = true;
            }
            Self::TakeHold {
                holds, handoff_ms, ..
            } => {
                if turn.holds as u64 != *holds
                    || turn.idle.as_ref().and_then(|i| i.handoff_at) != Some(*handoff_ms as i64)
                {
                    return Ok(Err(Error::Stale));
                }
                take = Some(Take::Hold);
            }
            Self::Deny { revision, resume } => {
                if c.read(tx, Slot::TestCommandDenied)?.stored().is_some() {
                    return Ok(Err(Error::Stale));
                }
                patches.push(c.patch(tx, Change::Deny(*revision))?);
                if *resume {
                    take = Some(Take::Resume);
                }
            }
        }
        if let Some(t) = take {
            turn.holds = i64::try_from(t.holds(turn.holds as u64))
                .map_err(|_| rusqlite::Error::InvalidQuery)?;
            turn.idle = None;
            write_turn = true;
            if !matches!(t, Take::Hold) {
                patches.push(clear()?);
            }
        }
        if write_turn {
            patches.push(c.patch(tx, Change::Turn(turn))?);
        }
        if !consumers::apply(tx, &patches)? {
            return Ok(Err(Error::Stale));
        }
        let advance =
            matches!(self, Self::ResetPrompt | Self::Prompt) || (take.is_some() && was_idle);
        Ok(Ok(if advance {
            Effect::Advanced
        } else {
            Effect::Retained
        }))
    }
}

fn increment(holds: u64) -> rusqlite::Result<i64> {
    i64::try_from(Take::Hold.holds(holds)).map_err(|_| rusqlite::Error::InvalidQuery)
}
