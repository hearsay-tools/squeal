use super::{Fence, Owner, Scope, check_root, identity, sides, timely};
use crate::{
    consumers::{self, Cleanup, Key, LeaveStamp, Pin},
    socket::Refusal,
    writer::{self, Effect, Job, Priority},
};
use squeal_hooks::{Generation, Harness, Hook, Lifecycle};
use squeal_store::StoreKind;
use std::{path::Path, time::Instant};

struct Target<'a> {
    key: Key,
    session: bool,
    expected: Option<&'a Generation>,
    harness: Harness,
    leave: Option<LeaveStamp>,
}

impl<'a> Target<'a> {
    fn child(pin: &'a Pin, harness: Harness, leave: Option<LeaveStamp>) -> Result<Self, Refusal> {
        if pin.key().identity().agent_id == "main" {
            return Err(Refusal::Invalid);
        }
        Ok(Self {
            key: pin.key().clone(),
            session: false,
            expected: Some(pin.generation()),
            harness,
            leave,
        })
    }
}

impl Owner {
    /// A successful call processed one target, even if it removed no rows.
    pub fn end(
        &self,
        root: &Path,
        hook: &Hook<Lifecycle>,
        at: i64,
        fence: &mut impl Fence,
        end: Instant,
    ) -> Result<Vec<Pin>, Refusal> {
        let (session, expected) = match &hook.action {
            Lifecycle::EndSession { generation } => (true, generation.as_ref()),
            Lifecycle::EndConsumer { generation } => (false, generation.as_ref()),
            _ => return Err(Refusal::Invalid),
        };
        let key = identity(&self.worktree(root)?, hook)?;
        self.depart(
            root,
            Target {
                key,
                session,
                expected,
                harness: hook.harness,
                leave: None,
            },
            at,
            fence,
            end,
        )
    }

    /// Internal Stop cleanup. Not a wire operation, never an unpinned lookup.
    pub fn end_child(
        &self,
        root: &Path,
        pin: &Pin,
        harness: Harness,
        at: i64,
        fence: &mut impl Fence,
        end: Instant,
    ) -> Result<(), Refusal> {
        self.depart(root, Target::child(pin, harness, None)?, at, fence, end)
            .map(drop)
    }

    /// Nonblocking child Stop only. Use the original prelude stamp and the
    /// post-settlement receipt pin in the fence. Never retry as an unmarked end.
    pub fn end_marked_child(
        &self,
        root: &Path,
        (pin, stamp): (&Pin, &LeaveStamp),
        harness: Harness,
        at: i64,
        fence: &mut impl Fence,
        end: Instant,
    ) -> Result<(), Refusal> {
        self.depart(
            root,
            Target::child(pin, harness, Some(*stamp))?,
            at,
            fence,
            end,
        )
        .map(drop)
    }

    // Called only under Owner exclusion, including on the offline path.
    pub(super) fn check_harness(
        &self,
        key: &Key,
        session: bool,
        harness: Harness,
    ) -> Result<(), Refusal> {
        let matches = writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
            let keys = if session {
                key.session_keys(tx)?
            } else {
                vec![key.clone()]
            };
            for k in keys {
                if let Some(pin) = k.resolve(tx)?
                    && pin.harness(tx)? != harness
                {
                    return Ok(false);
                }
            }
            Ok(true)
        })
        .map_err(|_| Refusal::Failed)?;
        if matches {
            Ok(())
        } else {
            Err(Refusal::Conflict)
        }
    }

    fn depart(
        &self,
        root: &Path,
        target: Target<'_>,
        at: i64,
        fence: &mut impl Fence,
        end: Instant,
    ) -> Result<Vec<Pin>, Refusal> {
        self.exclusive(end, || {
            let wt = self.worktree(root)?;
            let Target {
                key,
                session,
                expected,
                harness,
                leave,
            } = target;
            check_root(&wt, &key)?;
            self.check_harness(&key, session, harness)?;
            let expected = expected.cloned();
            let prior = self.resolve(&key)?;
            if expected.is_some() && prior.as_ref().map(Pin::generation) != expected.as_ref() {
                return Err(Refusal::Conflict);
            }
            // An already stale Stop must not revoke the resumed child. This
            // read alone cannot rule out a last write during the drain.
            if let Some(stamp) = leave {
                let pin = prior.as_ref().ok_or(Refusal::Conflict)?;
                if !writer::snapshot(&self.scratch, StoreKind::Main, |tx| stamp.current(tx, pin))
                    .map_err(|_| Refusal::Failed)?
                {
                    return Err(Refusal::Conflict);
                }
            }
            let scope = if session {
                Scope::Session(&key.identity().session_id)
            } else {
                Scope::One(&key)
            };
            timely(end)?;
            fence.revoke_and_drain(scope, end)?;
            self.worktree(root)?;
            let forget = self.forget;
            let ends = key.identity().clone();
            let job = Job::new(wt, Priority::Edit, move |tx| {
                let removed = if session {
                    consumers::end_session(tx, &key, expected.as_ref(), at)?
                        .ok_or(rusqlite::Error::InvalidQuery)?
                } else if let Some(pin) = &prior {
                    if let Some(stamp) = leave
                        && !stamp.current(tx, pin)?
                    {
                        return Ok(None);
                    }
                    if !pin.end(tx, at)? {
                        return Err(rusqlite::Error::InvalidQuery);
                    }
                    vec![pin.clone()]
                } else {
                    vec![]
                };
                for pin in &removed {
                    sides::forget(tx, pin, forget)?;
                }
                Ok(Some(removed))
            })
            // Consumer rows alone. The results that hooks have read stay, in this
            // worktree for the sessions still at work, in all others (032-706).
            .declared(move || match &*ends.agent_id {
                "main" => Effect::TurnEnded(ends.session_id.clone()),
                _ => Effect::no_result(),
            });
            let removed = self
                .submit(&self.main, job, end)?
                .ok_or(Refusal::Conflict)?;
            self.cleanup(&removed, end).and(fence.departed(&removed))?;
            Ok(removed)
        })
    }

    /// Probe a candidate outside SQL first. On a lost race with contact, the
    /// predicate can fail even after the old turn has been revoked and drained.
    pub fn expire(
        &self,
        root: &Path,
        pin: &Pin,
        now: i64,
        facts: Cleanup,
        fence: &mut impl Fence,
        end: Instant,
    ) -> Result<bool, Refusal> {
        self.exclusive(end, || {
            let wt = self.worktree(root)?;
            check_root(&wt, pin.key())?;
            if self.resolve(pin.key())?.as_ref() != Some(pin) {
                return Ok(false);
            }
            timely(end)?;
            fence.revoke_and_drain(Scope::One(pin.key()), end)?;
            self.worktree(root)?;
            let forget = self.forget;
            let exact = pin.clone();
            let job = Job::new(wt, Priority::Prune, move |tx| {
                if !exact.expire(tx, now, &facts)? {
                    return Ok(false);
                }
                sides::forget(tx, &exact, forget)?;
                Ok(true)
            })
            .no_observations();
            if !self.submit(&self.main, job, end)? {
                fence.bind(pin)?;
                return Ok(false);
            }
            let removed = std::slice::from_ref(pin);
            self.cleanup(removed, end).and(fence.departed(removed))?;
            Ok(true)
        })
    }
}
