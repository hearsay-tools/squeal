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
        // The marks of runners are no holds (032-1276).
        let held = |v: Option<&squeal_json::Value>| {
            let marks = v.and_then(|v| v.as_array()).into_iter().flatten();
            marks.into_iter().any(|m| !crate::context::of_runner(m))
        };
        slot == Slot::Holds && (!held(prior) || held(next))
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
    pub(super) end: Instant,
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
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn holds_back(&self) -> bool {
        self.held.is_some()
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

/// What a fresh cut is compared with once more. The store is in each.
#[derive(Clone, Copy, PartialEq)]
enum Against {
    #[cfg(feature = "daemon-allocator")]
    Store,
    /// Its publication, without another look at the disk.
    #[cfg(feature = "daemon-allocator")]
    Engine,
    Disk,
}

/// Which publication of which engine a read began with.
#[derive(PartialEq)]
pub(crate) struct Stand {
    registration: String,
    revision: i64,
    withdrawals: u64,
}
impl From<&Evidence> for Stand {
    fn from(e: &Evidence) -> Self {
        Self {
            registration: e.registration.clone(),
            revision: e.revision,
            withdrawals: e.withdrawals,
        }
    }
}

pub(crate) enum Movement {
    Inspection,
    Main,
}

impl Step<'_> {
    pub(crate) fn stand(&self) -> Option<Stand> {
        let fresh = self.guard.fresh.as_ref().map(|f| f.evidence());
        fresh.or(self.pending.as_ref()).map(Into::into)
    }

    /// Of an inspection: tests run, and since `then` the engine has neither
    /// begun with an edit nor withdrawn a key. Beside its runs it is not
    /// `ready` for a part of the time: it saves a result.
    pub(crate) fn only_results_since(&self, then: &Stand) -> bool {
        use squeal_scheduler::Phase;
        self.pending.as_ref().is_some_and(|e| {
            let runs = |f: &crate::registration::evidence::File| {
                matches!(f.phase, Some(Phase::Queued | Phase::Running(_)))
            };
            e.no_edit && !e.refining && Stand::from(e) == *then && e.files.iter().any(runs)
        })
    }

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
    pub(crate) fn settle(
        mut self,
        #[cfg(feature = "daemon-allocator")] question: Option<&mut Question>,
    ) -> io::Result<(delivery::Delta, Guard)> {
        let (mut draft, mut sides) = self.draft.take().ok_or(io::ErrorKind::InvalidInput)?;
        // Nothing is said of the edited files, so they may change.
        self.existing = self.existing.filter(|_| draft.hints());
        if let (Mode::Fresh(owner), Some(told)) = (self.mode, draft.take_told()) {
            self.guard.held = self.settle_told(owner, &told, &mut draft, &mut sides)?;
            return Ok((draft.complete(sides, None)?, self.guard));
        }
        let fresh = matches!(self.mode, Mode::Fresh(_));
        #[cfg(feature = "daemon-allocator")]
        if let Mode::Unanswered(env) = self.mode {
            let confirmed = match question {
                Some(question) => self.confirm(question, &mut draft)?,
                None => false,
            };
            if !confirmed {
                self.guard.held = self.add_passes(env, &mut draft)?;
            }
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

    /// Only a successful comparison can report movement. A driver may discard
    /// an uncommitted observation, never replay a submission or reuse its guard.
    pub(crate) fn movement(&self) -> io::Result<Option<Movement>> {
        self.compare(Against::Disk)
    }

    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn before_news(&self) -> io::Result<()> {
        match self.compare(Against::Store)? {
            None => Ok(()),
            Some(_) => Err(io::Error::other(Moved("Stop precheck changed"))),
        }
    }

    /// `recheck` of a cut whose evidence this very hook compared with the disk
    /// some ms ago. Only to end a turn without a word (032-1066): a message or
    /// a hold needs its own comparison.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn before_silent_end(&self) -> io::Result<()> {
        match self.compare(Against::Engine)? {
            None => Ok(()),
            Some(_) => Err(io::Error::other(Moved("main evidence changed"))),
        }
    }

    /// What is neither the engine's nor in the main store.
    pub(super) fn compare_outside(&self) -> io::Result<()> {
        let g = &self.guard;
        if Instant::now() >= g.end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let root = self.mode.environment().root();
        self.scratch.validate_root(root)?;
        #[cfg(test)]
        if self.facts.is_some()
            && let Some(run) = super::BEFORE_SIDES.take()
        {
            run();
        }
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
            return Err(io::Error::other(Moved("Stop side evidence changed")));
        }
        if let Some(old) = self.existing
            && !g.external.still(self.scratch, old, g.end)?
        {
            return Err(io::Error::other(Moved("edited paths changed")));
        }
        Ok(())
    }

    fn compare(&self, against: Against) -> io::Result<Option<Movement>> {
        let g = &self.guard;
        self.compare_outside()?;
        let root = self.mode.environment().root();
        let mut moved = None;
        match self.mode {
            #[cfg(feature = "daemon-allocator")]
            Mode::Fresh(_) if against == Against::Store => check_policy(root, g.external.policy())?,
            Mode::Fresh(owner) => {
                let fresh = g.fresh.as_ref().ok_or(io::ErrorKind::InvalidData)?;
                match against {
                    #[cfg(feature = "daemon-allocator")]
                    Against::Engine => fresh.stands(owner)?,
                    _ => fresh.confirm(owner)?,
                }
            }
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
