use super::*;
use crate::{
    consumers::{Patch, Slot},
    registration::Handle,
};
use rusqlite::{Result, Transaction};
use squeal_store::repos::Registration;

impl Plan<'_> {
    /// A walk read for a tool's news stays true while this worktree's key
    /// holds. All other plans keep the whole mark: a start confirms the
    /// inventory, a Stop acts on it.
    pub(super) fn allows_foreign_walks(&self) -> bool {
        matches!(self, Self::News(news) | Self::Told(news) if news.event == Event::Tool)
    }

    /// The news of a tool that edited. Its look accepts the launch of the edit
    /// lane, when `holds` allows it too.
    pub(super) fn edited(&self) -> bool {
        matches!(self, Self::News(news) | Self::Told(news) if news.edited && news.event == Event::Tool)
    }
}

/// Tool delivery always guards Holds. Clearing the last told hold prints
/// queued and running separately, unlike pending test news. Require the
/// prepared slot proof, never infer it from rendered text.
pub(crate) fn holds(patches: &[Patch]) -> bool {
    patches.iter().any(|patch| {
        let (_, slot, prior, next) = patch.retained();
        slot == Slot::Holds && (prior.is_none() || next.is_some())
    })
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
    /// Found by `settle` for a silent hook. It ends so, and marks nothing.
    moved: bool,
    held: Option<Held>,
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
            moved: false,
            held: None,
        }
    }
    pub(crate) fn take_held(&mut self) -> Option<Held> {
        self.held.take()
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
        if self.moved
            || Instant::now() >= self.end
            || self.pending.as_ref().is_some_and(|h| h.live().is_err())
            || !self.pin.current(tx)?
        {
            return Ok(false);
        }
        Ok(self.whole(tx)? && Instant::now() < self.end)
    }

    /// All that the read found.
    fn whole(&self, tx: &Transaction<'_>) -> Result<bool> {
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
        self.fresh
            .as_ref()
            .map_or(Ok(true), |g| g.revalidate_inventory(tx))
    }

    /// What a message about some files needs besides them.
    fn pinned(&self, tx: &Transaction<'_>, g: &CutGuard) -> Result<bool> {
        let Check::News(_, since) = &self.check else {
            return Err(rusqlite::Error::InvalidQuery);
        };
        Ok(g.live()
            && self.pin.current(tx)?
            && stop_facts::code_seen_up_to(tx, self.pin.key())? == *since)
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

    /// Ends `Plan::Told`, in place of `recheck`. A message that names test files
    /// needs the proof of those only. Other work of the worktree then costs
    /// no hook its news. Of several files, those that moved are left for the
    /// next hook. Silence and all other text keep the whole proof (032-584),
    /// but a silent hook whose evidence moved does not read again: its guard
    /// refuses every mark, and the next hook has the news.
    pub(crate) fn settle(mut self) -> io::Result<(delivery::Delta, Guard)> {
        let (mut draft, mut sides) = self.draft.take().ok_or(io::ErrorKind::InvalidInput)?;
        if let (Mode::Fresh(owner), Some(told)) = (self.mode, draft.take_told()) {
            self.guard.held = self.settle_told(owner, &told, &mut draft, &mut sides)?;
            return Ok((draft.complete(sides, None)?, self.guard));
        }
        let fresh = matches!(self.mode, Mode::Fresh(_));
        #[cfg(feature = "daemon-allocator")]
        if let Mode::Unanswered(owner) = self.mode {
            self.guard.held = self.add_passes(owner, &mut draft)?;
        }
        let delta = draft.complete(sides, None)?;
        if self.edited
            && let Some(g) = &mut self.guard.fresh
        {
            g.allow_edit_launch = holds(&delta.prepared.bundle.patches);
        }
        match self.recheck() {
            // Another read costs as much again, to say nothing in most cases.
            Err(e) if fresh && !delta.prepared.vote && published(&e) => {
                self.guard.moved = true;
                self.guard.held = Some(Held::unnamed("the results changed during the read"));
            }
            result => result?,
        }
        Ok((delta, self.guard))
    }

    /// The last snapshot decides everything that the message says. A header
    /// that counts, or speaks for all, needs the whole proof there. Without it
    /// the news goes out alone, and the header stays owed.
    fn settle_told(
        &self,
        owner: &Owner<'_>,
        told: &test_news::Told,
        draft: &mut delivery::Draft<'_>,
        sides: &mut delivery::Reads,
    ) -> io::Result<Option<Held>> {
        let g = self.guard.fresh.as_ref();
        let g = g.ok_or(io::ErrorKind::InvalidData)?;
        let seen = g.look(owner, told, self.edited && draft.holds())?;
        #[cfg(test)]
        if let Some(run) = AFTER_LOOK.take() {
            run();
        }
        self.compare_outside()?;
        let held = writer::snapshot(self.scratch, StoreKind::Main, |tx| {
            if !self.guard.pinned(tx, g)? {
                return Err(test_news::changed());
            }
            let mut moved = seen.told;
            moved.extend(told.replaced(tx, g.evidence())?);
            let whole = || match self.guard.whole(tx) {
                Err(e) if is_moved(&e) => Ok(false),
                whole => whole,
            };
            if moved.is_empty() && (!draft.tells_others(sides) || seen.whole && whole()?) {
                return Ok(None);
            }
            let held = Held::of(moved.iter(), "its result or key changed during the read");
            let left = draft.leave_out(tx, &self.guard.external, g.evidence(), moved, sides);
            // The slots may be of a later result than the read.
            left.map_err(|e| match e {
                rusqlite::Error::InvalidQuery => test_news::changed(),
                e => e,
            })?;
            Ok(held)
        })?;
        if Instant::now() >= self.guard.end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(held)
    }

    /// Beside a listing that goes on. A saved pass can be older than the last
    /// edit, so one look at the disk after the read decides which files it
    /// still holds for (032-584). Without an answer the failures are told
    /// alone, as before. Costs nothing when no pass is held back.
    #[cfg(feature = "daemon-allocator")]
    fn add_passes(
        &self,
        owner: &Owner<'_>,
        draft: &mut delivery::Draft<'_>,
    ) -> io::Result<Option<Held>> {
        let Some(passes) = draft.passes().map_err(io::Error::other)? else {
            return Ok(None);
        };
        let ext = &self.guard.external;
        let Some(now) = owner.standing(ext, self.guard.end)? else {
            return Ok(Held::of(passes.names(), "the engine did not confirm it"));
        };
        writer::snapshot(self.scratch, StoreKind::Main, |tx| {
            let mut proven = passes.proven(&now);
            let replaced = passes.replaced(tx, &now)?;
            proven.retain(|file| !replaced.contains(file));
            let left = passes.names().filter(|name| !proven.contains(*name));
            let held = Held::of(left, "the engine says it is not current");
            if !proven.is_empty() {
                draft.add_passes(tx, ext, proven)?;
            }
            Ok(held)
        })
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

    /// What is neither the engine's nor in the main store.
    fn compare_outside(&self) -> io::Result<()> {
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
        Ok(())
    }

    fn compare(&self, confirm: bool) -> io::Result<Option<Movement>> {
        let g = &self.guard;
        self.compare_outside()?;
        let root = self.mode.environment().root();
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
