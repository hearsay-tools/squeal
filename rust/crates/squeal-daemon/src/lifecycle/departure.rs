use super::{Fence, Owner, Scope, check_root, identity, sides, timely};
use crate::{
    consumers::{self, Cleanup, Pin},
    socket::Refusal,
    writer::{Job, Priority},
};
use squeal_hooks::{Hook, Lifecycle};
use std::{path::Path, time::Instant};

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
        self.exclusive(end, || {
            let wt = self.worktree(root)?;
            let key = identity(&wt, hook)?;
            let (session, expected) = match &hook.action {
                Lifecycle::EndSession { generation } => (true, generation.clone()),
                Lifecycle::EndConsumer { generation } => (false, generation.clone()),
                _ => return Err(Refusal::Invalid),
            };
            let prior = self.resolve(&key)?;
            if expected.is_some() && prior.as_ref().map(Pin::generation) != expected.as_ref() {
                return Err(Refusal::Conflict);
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
            let job = Job::new(wt, Priority::Edit, move |tx| {
                let removed = if session {
                    consumers::end_session(tx, &key, expected.as_ref(), at)?
                        .ok_or(rusqlite::Error::InvalidQuery)?
                } else if let Some(pin) = &prior {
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
                Ok(removed)
            });
            let removed = self.submit(&self.main, job, end)?;
            self.cleanup(&removed, end)?;
            fence.departed(&removed)?;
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
            });
            if !self.submit(&self.main, job, end)? {
                fence.bind(pin)?;
                return Ok(false);
            }
            let removed = std::slice::from_ref(pin);
            self.cleanup(removed, end)?;
            fence.departed(removed)?;
            Ok(true)
        })
    }
}
