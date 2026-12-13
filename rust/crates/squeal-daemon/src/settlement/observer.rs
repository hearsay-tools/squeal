//! Private Slow observer (032-192). Never accept issue inputs from tag 12.
//! Caller proves absence and holds lifetime at issue and private termination.
//! On arrival resolve *local* pins under lifecycle exclusion, compare the
//! original prior and policy, and supply their read-only transaction guards
//! (including any accepted handoff). Recheck before dispatch and effects.
//! A registration-wide wait record alone never authenticates progress.
//!
//! Use the same absolute `by` for the whole exchange. A late commit can
//! cost a hold or strand a slot. Never retry. On `Ambiguous`, revoke and
//! drain before re-enrollment. Only issue reaps old slots. A clock in a
//! different namespace on this boot cannot prove expiry; that slot counts
//! until verified expiry, turn change, departure or a new boot.
mod slots;

use super::{Action, Authority, Error, Held, Pin, Result, await_result, matches, turn::Effect};
use crate::{
    consumers::{Slot, TurnStamp},
    socket::native::Stamp,
};
use rusqlite::Transaction;
use squeal_keys::digest::sha256;
use std::{
    io::Read,
    time::{Duration, Instant},
};

/// Supplied locally by the trusted join. `digest` covers the exact clone,
/// build, settings, hook, policy, identity, durable stamp, original clock
/// evidence and expiry. `clock` hashes the complete clock domain. Sample the
/// verified domain's ticks again at each operation, with `sampled` the local
/// Instant just before that sample. Do not extend the original expiry.
#[derive(Clone, Copy)]
pub struct Binding {
    pub digest: [u8; 32],
    pub boot: [u8; 16],
    pub clock: [u8; 32],
    pub now_ns: u64,
    pub expires_ns: u64,
    pub sampled: Instant,
}

const HOUR_NS: u64 = 3_600_000_000_000;

impl Binding {
    fn deadline(&self, by: Instant) -> Result<Instant> {
        let left = self
            .expires_ns
            .checked_sub(self.now_ns)
            .ok_or(Error::Expired)?;
        let now = Instant::now();
        if left > HOUR_NS || self.sampled > now {
            return Err(Error::Stale);
        }
        let until = self
            .sampled
            .checked_add(Duration::from_nanos(left))
            .ok_or(Error::Expired)?;
        Ok(by.min(until))
    }
}

/// Child memory only. Do not log, persist, clone into a poll or send both
/// secrets at once. Release b only after the trusted server's challenge echo.
pub struct Issued {
    pub stamp: Stamp,
    pub a: [u8; 32],
    pub b: [u8; 32],
}

/// Private terminal Stop. A hold also needs a checked handoff in `check`:
/// its public millisecond alone cannot distinguish consecutive Ends.
pub struct Hold {
    pub holds: u64,
    pub handoff_ms: u64,
    pub revision: u64,
}

enum Operation {
    Issue {
        first: [u8; 32],
        second: [u8; 32],
    },
    Burn {
        first: [u8; 32],
        terminal: Option<([u8; 32], Option<Hold>)>,
    },
}

impl<P> Authority<Held, P> {
    /// Synchronize alongside fast Stop preparation, as for record_wait_stamped.
    /// No entropy reads under the receipt gate or in SQL. Only the two
    /// commitments cross the writer queue.
    pub fn record_wait_issue(
        &self,
        pin: &Pin,
        turn: &TurnStamp,
        binding: Binding,
        by: Instant,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
    ) -> Result<(Pin, Issued)> {
        let mut a = [0; 32];
        let mut b = [0; 32];
        std::fs::File::open("/dev/urandom")
            .and_then(|mut f| {
                f.read_exact(&mut a)?;
                f.read_exact(&mut b)
            })
            .map_err(|_| Error::Entropy)?;
        let first = sha256(&[&a]);
        let second = sha256(&[&b]);
        if first == second {
            return Err(Error::Entropy);
        }
        let op = Operation::Issue { first, second };
        let (pin, _) = self.observer(pin, turn, binding, op, by, check)?;
        Ok((
            pin,
            Issued {
                stamp: turn.stamp(None),
                a,
                b,
            },
        ))
    }

    /// First contact only. Hand the returned SHA-256(b) directly to 193;
    /// never return it to the caller on the wire. Loss after burn is final.
    pub fn consume_observer(
        &self,
        pin: &Pin,
        turn: &TurnStamp,
        binding: Binding,
        a: [u8; 32],
        by: Instant,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
    ) -> Result<(Pin, [u8; 32])> {
        let op = Operation::Burn {
            first: sha256(&[&a]),
            terminal: None,
        };
        self.observer(pin, turn, binding, op, by, check)
    }

    /// Private completion instead of transfer. Charge the hold and rotate
    /// both turns in the burn job, or consume silently without any hold.
    pub fn finish_observer(
        &self,
        pin: &Pin,
        turn: &TurnStamp,
        binding: Binding,
        terminal: (Issued, Option<Hold>),
        by: Instant,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
    ) -> Result<Pin> {
        let (issued, hold) = terminal;
        if issued.stamp != turn.stamp(None)
            || hold.as_ref().is_some_and(|h| {
                [h.holds, h.revision, h.handoff_ms]
                    .into_iter()
                    .any(|n| n > squeal_json::MAX_SAFE_INTEGER as u64)
            })
        {
            return Err(Error::Stale);
        }
        let op = Operation::Burn {
            first: sha256(&[&issued.a]),
            terminal: Some((sha256(&[&issued.b]), hold)),
        };
        self.observer(pin, turn, binding, op, by, check)
            .map(|(pin, _)| pin)
    }

    fn observer(
        &self,
        pin: &Pin,
        turn: &TurnStamp,
        binding: Binding,
        op: Operation,
        by: Instant,
        check: impl Fn(&Transaction<'_>) -> rusqlite::Result<bool> + Send + 'static,
    ) -> Result<(Pin, [u8; 32])> {
        let c = turn.consumer();
        let harness = pin.identity().harness;
        if !matches(pin, self.worktree(), c)
            || c.key().identity().agent_id != "main"
            || harness.traits().waiting_stop.is_none()
        {
            return Err(Error::Stale);
        }
        let by = binding.deadline(by)?;
        // writing atomically requires this pin and no unpublished writer,
        // and keeps that exclusion until the commit outcome is known.
        let submission = self.writing(pin, None, matches!(op, Operation::Issue { .. }), by)?;
        let turn = turn.clone();
        let ticket = submission.main(move |tx| {
            let c = turn.consumer();
            if Instant::now() >= by {
                return Ok(Err(Error::Expired));
            }
            if !turn.current(tx)? || c.harness(tx)? != harness || !check(tx)? {
                return Ok(Err(Error::Stale));
            }
            let slots = slots::load(tx)?;
            match &op {
                Operation::Issue { first, second } => {
                    if slots.contains(first) || slots.contains(second) {
                        return Ok(Err(Error::Entropy));
                    }
                    let Some(vacancy) = slots.vacancy(tx, binding)? else {
                        return Ok(Err(Error::Busy));
                    };
                    if Instant::now() >= by {
                        return Ok(Err(Error::Expired));
                    }
                    if let Err(e) = Action::RecordWait.checked(tx, c, harness, |_| Ok(true))? {
                        return Ok(Err(e));
                    }
                    vacancy.issue(tx, &turn, binding, *first, *second)?;
                    Ok(Ok((false, *second)))
                }
                Operation::Burn { first, terminal } => {
                    let Some(slot) = slots.find(&turn, binding, first) else {
                        return Ok(Err(Error::Stale));
                    };
                    if !c.read(tx, Slot::StopWait)?.waits(harness)
                        || terminal.as_ref().is_some_and(|(b, _)| *b != slot.second)
                    {
                        return Ok(Err(Error::Stale));
                    }
                    if Instant::now() >= by {
                        return Ok(Err(Error::Expired));
                    }
                    let mut advance = false;
                    if let Some((_, Some(hold))) = terminal {
                        let action = Action::TakeHold {
                            holds: hold.holds,
                            handoff_ms: hold.handoff_ms,
                            revision: hold.revision,
                        };
                        match action.checked(tx, c, harness, |_| Ok(true))? {
                            Ok(Effect::Advanced) => advance = true,
                            Ok(_) => return Err(rusqlite::Error::InvalidQuery),
                            Err(e) => return Ok(Err(e)),
                        }
                    }
                    slot.delete(tx)?;
                    Ok(Ok((advance, slot.second)))
                }
            }
        });
        let result = ticket
            .map_err(Error::from)
            .and_then(|t| await_result(t, by))
            .and_then(|r| r);
        if matches!(result, Err(Error::Ambiguous)) {
            return Err(Error::Ambiguous);
        }
        let next = submission.finish(matches!(result, Ok((true, _))))?;
        let (_, second) = result?;
        if Instant::now() >= by {
            return Err(Error::Expired);
        }
        Ok((next, second))
    }
}
