//! First main Stop only. Freeze the registration, not a held delivery diff.
//! Producer rows may change while Main admits a header. Never re-seed from
//! those rows on commit. Only the prior *destinations* authorize replacement.
mod prior;

use super::{Budget, RegistrationLine, Side, Target, code, lint, patch, set};
use crate::{
    consumers::{Absence, Key},
    lifecycle::{Owner, Sides},
    scratch::Scratch,
    socket::Refusal,
    writer::{self, Job, Priority},
};
use rusqlite::{Connection, Result};
use squeal_store::repos::{Consumer, Registration};
use std::{cell::Cell, rc::Rc, time::Instant};

/// The owner keeps lifecycle exclusion from preparation through binding.
/// No transaction, writer ticket or borrowed database cell escapes a read.
pub struct StopSides<'a> {
    pub(crate) owner: &'a Owner,
    pub(crate) key: Key,
    pub(crate) absence: Absence,
    pub(crate) at: i64,
    pub(crate) end: Instant,
    pub(crate) code: Option<Guarded>,
    pub(crate) lint: Option<Guarded>,
    pub(crate) lines: String,
    /// The evidence moved and nothing is written. Never set once Main committed.
    pub(crate) moved: Rc<Cell<bool>>,
}

/// Ordinary registrations calculate and apply this in one writer job.
#[derive(PartialEq)]
pub(super) struct Seed {
    pub record: patch::Record,
    pub line: RegistrationLine,
    pub awaited: bool,
}
impl Seed {
    pub fn apply(&self, db: &Connection, side: Side, t: &Target) -> Result<()> {
        patch::seed(db, side, t, &self.record)?;
        if self.awaited {
            set(db, &format!("awaited:{}", t.consumer.worktree_id), "1")?;
        }
        Ok(())
    }
}

pub(crate) struct Guarded {
    side: Side,
    clone_id: String,
    policy: Sides,
    frozen: Frozen,
}

#[derive(PartialEq)]
struct Frozen {
    seed: Seed,
    prior: prior::Prior,
    producer: [u8; 32],
}

impl Guarded {
    pub(crate) fn read(
        scratch: &Scratch,
        side: Side,
        c: &Consumer,
        at: i64,
        policy: &Sides,
    ) -> std::result::Result<Option<Self>, Refusal> {
        match side {
            Side::Code if policy.code.is_none() => return Ok(None),
            Side::Lint if !policy.lint => return Ok(None),
            _ => {}
        }
        let policy = Sides {
            code: policy.code,
            lint: policy.lint,
            not_measured: if side == Side::Code {
                policy.not_measured.clone()
            } else {
                vec![]
            },
        };
        let (frozen, _) = sample(scratch, side, c, at, &policy)?;
        Ok(Some(Self {
            side,
            clone_id: scratch.clone_id().into(),
            policy,
            frozen,
        }))
    }

    fn recheck(
        &self,
        scratch: &Scratch,
        c: &Consumer,
        at: i64,
    ) -> std::result::Result<Decision, Refusal> {
        if self.clone_id != scratch.clone_id() {
            return Err(Refusal::Invalid);
        }
        let (current, decision) = sample(scratch, self.side, c, at, &self.policy)?;
        if current != self.frozen {
            return Err(Refusal::Conflict);
        }
        Ok(decision)
    }

    pub(crate) fn line(&self) -> &RegistrationLine {
        &self.frozen.seed.line
    }

    pub(crate) fn apply(self, target: Target, end: Instant) -> Job<bool> {
        let Frozen { seed, prior, .. } = self.frozen;
        Job::new(
            target.consumer.worktree_id.clone(),
            Priority::Edit,
            move |db| {
                if Instant::now() >= end
                    || prior != prior::Prior::read(db, self.side, &target.consumer, seed.awaited)?
                {
                    return Ok(false);
                }
                seed.apply(db, self.side, &target)?;
                if Instant::now() >= end {
                    return Err(rusqlite::Error::InvalidQuery);
                }
                Ok(true)
            },
        )
    }
}

enum Decision {
    Code(code::Complexity, Vec<code::Crossing>),
    Lint {
        open: Vec<(String, String)>,
        blocking: Vec<lint::LintCheck>,
    },
}

fn sample(
    scratch: &Scratch,
    side: Side,
    c: &Consumer,
    at: i64,
    policy: &Sides,
) -> std::result::Result<(Frozen, Decision), Refusal> {
    writer::snapshot(scratch, side.store(), |db| {
        let mut budget = Budget::stop();
        let (seed, decision) = match side {
            Side::Code => {
                let complexity = policy.code.ok_or(rusqlite::Error::InvalidQuery)?;
                let (seed, crossings) =
                    code::plan(db, c, at, complexity, &policy.not_measured, &mut budget)?;
                (seed, Decision::Code(complexity, crossings))
            }
            Side::Lint => {
                let wt = &c.worktree_id;
                let (seed, cut) = lint::plan(db, wt, at, &mut budget)?;
                let mut open = Vec::new();
                lint::stop::open(db, wt, &mut budget, |path, tool| {
                    open.push((path.to_owned(), tool.to_owned()));
                    Ok(())
                })?;
                let blocking = lint::stop::candidates(db, wt, cut, &mut budget, |_| true)?;
                (seed, Decision::Lint { open, blocking })
            }
        };
        let prior = prior::Prior::read(db, side, c, seed.awaited)?;
        Ok((
            Frozen {
                seed,
                prior,
                producer: budget.finish(),
            },
            decision,
        ))
    })
    .map_err(|_| Refusal::Failed)
}

/// Validated input to the Main job, not permission to register or pay a view.
pub struct StopEvidence {
    pub(crate) key: Key,
    pub(crate) at: i64,
    pub(crate) command: String,
    code: Option<Decision>,
    lint: Option<Decision>,
}

impl StopSides<'_> {
    /// Call last before submission. The returned data matches both original
    /// seeds, including their producer reads. Never refresh a moved plan: it
    /// is a Conflict, and the caller can start over from a new one.
    pub fn decision_evidence(
        &self,
        scratch: &Scratch,
        command: &str,
    ) -> std::result::Result<StopEvidence, Refusal> {
        self.render(command)?;
        #[cfg(test)]
        if let Some(run) = crate::hook_read::BEFORE_SIDES.take() {
            run();
        }
        let check = |plan: &Option<Guarded>| {
            if Instant::now() >= self.end {
                return Err(Refusal::Unavailable);
            }
            plan.as_ref()
                .map(|p| p.recheck(scratch, self.key.identity(), self.at))
                .transpose()
        };
        let code = check(&self.code)?;
        let lint = check(&self.lint)?;
        if Instant::now() >= self.end {
            return Err(Refusal::Unavailable);
        }
        Ok(StopEvidence {
            key: self.key.clone(),
            at: self.at,
            command: command.into(),
            code,
            lint,
        })
    }
}

impl StopEvidence {
    pub(crate) fn code_reason(
        &self,
        bound: Option<&Registration>,
        policy: code::Complexity,
    ) -> Result<Option<String>> {
        let Some(Decision::Code(expected, crossings)) = &self.code else {
            return Err(rusqlite::Error::InvalidQuery);
        };
        if policy != *expected {
            return Err(rusqlite::Error::InvalidQuery);
        }
        Ok(bound.and_then(|r| {
            code::reason(
                crossings.iter().filter(|c| super::own(r, c.revision)),
                policy,
                &self.command,
            )
        }))
    }

    pub(crate) fn lint(
        &self,
        bound: Option<&Registration>,
        enabled: bool,
    ) -> Result<(&[(String, String)], lint::Lint)> {
        let Some(Decision::Lint { open, blocking }) = &self.lint else {
            return Err(rusqlite::Error::InvalidQuery);
        };
        // The seed's mark is max(transition), with no deferred ids. At this
        // same producer cut changes::plan has no candidates. Even failures
        // past the display cap are told by count, not untold deltas.
        let mut lint = lint::Lint::default();
        if enabled && let Some(bound) = bound {
            lint.blocking.extend(
                blocking
                    .iter()
                    .filter(|c| super::own(bound, c.revision))
                    .cloned(),
            );
        }
        Ok((open, lint))
    }
}
