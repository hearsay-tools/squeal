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
use squeal_store::repos::Consumer;
use std::time::Instant;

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
}

/// Ordinary registrations calculate and apply this in one writer job.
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
    prior: prior::Prior,
    seed: Seed,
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
        writer::snapshot(scratch, side.store(), |db| {
            let mut budget = Budget::stop();
            let seed = match side {
                Side::Code => code::plan(
                    db,
                    c,
                    at,
                    policy.code.ok_or(rusqlite::Error::InvalidQuery)?,
                    &policy.not_measured,
                    &mut budget,
                )?,
                Side::Lint => lint::plan(db, &c.worktree_id, at, &mut budget)?,
            };
            let prior = prior::Prior::read(db, side, c, seed.awaited)?;
            Ok(Some(Self { side, prior, seed }))
        })
        .map_err(|_| Refusal::Failed)
    }

    pub(crate) fn line(&self) -> &RegistrationLine {
        &self.seed.line
    }

    pub(crate) fn apply(self, target: Target, end: Instant) -> Job<bool> {
        Job::new(
            target.consumer.worktree_id.clone(),
            Priority::Edit,
            move |db| {
                if Instant::now() >= end
                    || self.prior
                        != prior::Prior::read(db, self.side, &target.consumer, self.seed.awaited)?
                {
                    return Ok(false);
                }
                self.seed.apply(db, self.side, &target)?;
                if Instant::now() >= end {
                    return Err(rusqlite::Error::InvalidQuery);
                }
                Ok(true)
            },
        )
    }
}
