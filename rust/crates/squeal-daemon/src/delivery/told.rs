//! A message of tests beside other work of the worktree (032-584).
use super::*;
use squeal_store::repos::TestFileRef;
use std::collections::HashSet;

/// Only what an agent reads between its tool calls. A start confirms the
/// whole worktree, a Stop acts on it.
pub(super) fn named(
    req: &Request<'_>,
    fresh: Option<&Evidence>,
    read: &test_news::Read,
    plan: &news::Plan<'_>,
) -> Result<Option<test_news::Told>> {
    let named = fresh.is_some()
        && matches!(req.event, Event::Tool | Event::Prompt)
        && !plan.entries.is_empty();
    named.then(|| read.told(plan)).transpose()
}

impl Draft<'_> {
    pub(crate) fn take_told(&mut self) -> Option<test_news::Told> {
        self.told.take()
    }

    /// Whether the message says more than what became of its own files. A line
    /// of code names the number of tests that load it, a warning that none does.
    pub(crate) fn tells_others(&self, (code, ..): &Reads) -> bool {
        self.projection.context.tells_others()
            || self
                .projection
                .warning
                .as_ref()
                .is_some_and(|(w, _)| w.line.is_some() || !w.append_uncovered.is_empty())
            || self.loaders.is_some() && !code.lines.is_empty()
    }

    /// `guard::holds`, before the message is complete.
    pub(crate) fn holds(&self) -> bool {
        crate::hook_read::holds(&self.projection.context.held)
    }

    /// Plans the same read again for its files alone, without those that moved.
    /// Nothing marks these as told, so the next hook has their news. All that
    /// was to be said of other files stays owed. The slots are read anew: what
    /// they decide depends on the entries.
    pub(crate) fn leave_out(
        &mut self,
        tx: &Transaction<'_>,
        ext: &External,
        fresh: &Evidence,
        mut moved: HashSet<TestFileRef>,
        (code, ..): &mut Reads,
    ) -> Result<()> {
        let req = self.request;
        moved.extend(self.read.withheld().iter().cloned());
        self.scope = Scope::Without(moved);
        let snapshot = self.read.snapshot(req.roots);
        let plan = self.scope.plan(&snapshot);
        if plan.entries.is_empty() {
            return Err(test_news::changed());
        }
        self.alone(tx, ext, Some(fresh))?;
        if self.loaders.is_some() {
            *code = Default::default();
        }
        Ok(())
    }

    /// Whether a read beside a busy engine has something to tell already.
    pub(crate) fn tells_failures(&self) -> bool {
        self.entries
    }

    /// What a read beside a busy engine cannot confirm: the failures that it
    /// tells, and the passes that it holds back.
    pub(crate) fn unconfirmed(&self) -> Result<Option<test_news::Told>> {
        if !matches!(self.scope, Scope::Failures(_)) {
            return Ok(None);
        }
        let snapshot = self.read.snapshot(self.request.roots);
        let ran = |e: &news::Entry<'_>| {
            let seen = e.state.map(|s| s.seen.outcome);
            matches!(seen, Some(news::Outcome::Pass | news::Outcome::Fail))
        };
        let plan = news::plan(&snapshot, Some(&ran));
        let any = !plan.entries.is_empty();
        any.then(|| self.read.told(&plan)).transpose()
    }

    /// Says of these failures that they hold. The message stays the same.
    pub(crate) fn confirm(&mut self, proven: HashSet<TestFileRef>) {
        self.scope = Scope::Failures(proven);
    }

    /// Tells also the passes of the files that are proven now.
    pub(crate) fn add_passes(
        &mut self,
        tx: &Transaction<'_>,
        ext: &External,
        proven: HashSet<TestFileRef>,
    ) -> Result<()> {
        if !self.request.pin.current(tx)? {
            return Err(Error::InvalidQuery);
        }
        self.scope = Scope::Failures(proven);
        self.alone(tx, ext, None)?;
        // The read alone may have had nothing to tell.
        self.entries = true;
        self.alongside = None;
        self.bundle.contact = Contact::Delivered;
        Ok(())
    }

    /// Of the entries that `scope` leaves, and nothing of other files.
    fn alone(
        &mut self,
        tx: &Transaction<'_>,
        ext: &External,
        fresh: Option<&Evidence>,
    ) -> Result<()> {
        let req = self.request;
        let snapshot = self.read.snapshot(req.roots);
        let (files, failed) = report(&self.scope.plan(&snapshot))?;
        let report = context::Report {
            transitions: true,
            failed,
            side: false,
            alone: true,
            files: &files,
        };
        let mut context = ext.delivery(
            tx,
            req.pin,
            &self.status,
            fresh,
            req.display,
            (req.event, report),
        )?;
        scope::guard_told(tx, req, &mut context, None)?;
        self.projection = Projection {
            context,
            warning: None,
        };
        Ok(())
    }
}
