use super::*;
use crate::{consumers::Slot, registration::Handle};
use rusqlite::{Result, Transaction};
use squeal_store::repos::Registration;

impl Plan<'_> {
    /// A walk read for a tool's news stays true while this worktree's key
    /// holds. All other plans keep the whole mark: a start confirms the
    /// inventory, a Stop acts on it.
    pub(super) fn allows_foreign_walks(&self) -> bool {
        matches!(self, Self::News(news) if news.event == Event::Tool)
    }

    pub(super) fn allows_edit_launch(&self, delta: &delivery::Delta) -> bool {
        let Self::News(news) = self else { return false };
        // Tool delivery always guards Holds. Clearing the last told hold
        // prints queued and running separately, unlike pending test news.
        // Require the prepared slot proof, never infer it from rendered text.
        news.edited
            && news.event == Event::Tool
            && delta.prepared.bundle.patches.iter().any(|patch| {
                let (_, slot, prior, next) = patch.retained();
                slot == Slot::Holds && (prior.is_none() || next.is_some())
            })
    }
}

pub(super) enum Check {
    Stop(Box<stop_facts::Guard>),
    News(Box<test_news::Guard>, Option<Registration>),
}

/// Transfer only to an immediate writer. At a held vote use just the held bundle.
pub struct Guard {
    external: External,
    fresh: Option<CutGuard>,
    pending: Option<Handle>,
    pin: Pin,
    end: Instant,
    check: Check,
}
impl Guard {
    pub(super) fn new(
        req: &Request<'_>,
        mode: Mode<'_>,
        fresh: Option<CutGuard>,
        external: External,
        check: Check,
    ) -> Self {
        let pending = match mode {
            Mode::Pending(o) => Some(o.handle().clone()),
            _ => None,
        };
        Self {
            external,
            fresh,
            pending,
            pin: req.pin.clone(),
            end: req.end,
            check,
        }
    }
    pub fn external(&self) -> &External {
        &self.external
    }

    /// After movement validation, a group request keeps the original policy,
    /// not the result guard (the publication itself will change the results).
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn into_policy(self) -> squeal_policy::LoadedPolicy {
        self.external.into_policy()
    }

    /// In the main writer, alongside the authority's original turn and lease checks.
    pub fn revalidate(&self, tx: &Transaction<'_>) -> Result<bool> {
        if Instant::now() >= self.end
            || self.pending.as_ref().is_some_and(|h| h.live().is_err())
            || !self.pin.current(tx)?
        {
            return Ok(false);
        }
        // Both variants compare test news once. A key withdrawn at the same
        // revision is movement, not an invalid inventory projection.
        let valid = match &self.check {
            Check::Stop(g) => g.revalidate(tx, &self.external)?,
            Check::News(tests, since) => {
                tests.revalidate(tx)? && stop_facts::code_seen_up_to(tx, self.pin.key())? == *since
            }
        };
        if !valid {
            return Ok(false);
        }
        if let Some(g) = &self.fresh
            && !g.revalidate_inventory(tx)?
        {
            return Ok(false);
        }
        Ok(Instant::now() < self.end)
    }
}

pub(crate) enum Movement {
    Inspection,
    Main,
}

impl Step<'_> {
    /// No transaction, reservation-map lock or external wait may surround this call.
    pub fn recheck(&self) -> io::Result<()> {
        match self.movement()? {
            None => Ok(()),
            Some(Movement::Inspection) => Err(io::Error::other(Moved("inspection changed"))),
            Some(Movement::Main) => Err(io::Error::other(Moved("main evidence changed"))),
        }
    }

    /// Only a successful comparison can report movement. A driver may discard
    /// an uncommitted observation, never replay a submission or reuse its guard.
    pub(crate) fn movement(&self) -> io::Result<Option<Movement>> {
        self.compare(true)
    }

    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn before_news(&self) -> io::Result<()> {
        match self.compare(false)? {
            None => Ok(()),
            Some(_) => Err(io::Error::other(Moved("Stop precheck changed"))),
        }
    }

    fn compare(&self, confirm: bool) -> io::Result<Option<Movement>> {
        let g = &self.guard;
        if Instant::now() >= g.end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let root = self.mode.environment().root();
        self.scratch.validate_root(root)?;
        if let Some(f) = &self.facts
            && !f.recheck_sides(
                self.scratch,
                self.at,
                self.display
                    .command
                    .as_str()
                    .ok_or(io::ErrorKind::InvalidInput)?,
            )?
        {
            return Err(io::Error::other("Stop side evidence changed"));
        }
        if let Some(old) = self.existing
            && g.external.existing(self.scratch, &g.pin, g.end)? != *old
        {
            return Err(io::Error::other("edited paths changed"));
        }
        let mut moved = None;
        match self.mode {
            Mode::Fresh(_) if !confirm => check_policy(root, g.external.policy())?,
            Mode::Fresh(owner) => g
                .fresh
                .as_ref()
                .ok_or(io::ErrorKind::InvalidData)?
                .confirm(owner)?,
            Mode::Pending(owner) => {
                check_policy(root, g.external.policy())?;
                let before = self.pending.as_ref().ok_or(io::ErrorKind::InvalidData)?;
                let after = owner.inspect(g.end)?;
                if after.fresh
                    || after.registration != before.registration
                    || after.loaded() != before.loaded()
                {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                if after != *before {
                    moved = Some(Movement::Inspection);
                }
            }
            Mode::History(_) | Mode::Unanswered(_) | Mode::RecordedStop(_) => {
                check_policy(root, g.external.policy())?
            }
        }
        let valid = writer::snapshot(self.scratch, StoreKind::Main, |tx| {
            // The engine goes on publishing beside this read, which claims no
            // more than what was recorded at its revision (032-545).
            let valid = match self.mode {
                Mode::Unanswered(_) => g.pin.current(tx)?,
                _ => g.revalidate(tx)?,
            };
            if !valid && !g.pin.current(tx)? {
                return Err(rusqlite::Error::QueryReturnedNoRows);
            }
            Ok(valid)
        })?;
        if !valid {
            if let Mode::Fresh(owner) | Mode::Pending(owner) = self.mode {
                owner.handle().live()?;
            }
            moved.get_or_insert(Movement::Main);
        }
        if Instant::now() >= g.end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(moved)
    }
}
