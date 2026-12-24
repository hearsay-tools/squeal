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
    /// Present again after `leave_out`, for the files that are left.
    pub(crate) fn take_told(&mut self) -> Option<test_news::Told> {
        self.told.take()
    }

    /// See `Delivery::counts_others`.
    pub(crate) fn counts_others(&self) -> bool {
        self.projection.context.counts_others()
    }

    /// Plans the same read again without the files that moved. Nothing marks
    /// them as told, so the next hook has their news. The slots are read anew:
    /// what they decide depends on the entries.
    pub(crate) fn leave_out(
        &mut self,
        tx: &Transaction<'_>,
        ext: &External,
        fresh: &Evidence,
        mut moved: HashSet<TestFileRef>,
    ) -> Result<()> {
        let req = self.request;
        if !req.pin.current(tx)? {
            return Err(Error::InvalidQuery);
        }
        moved.extend(self.read.withheld().iter().cloned());
        self.scope = Scope::Without(moved);
        let snapshot = self.read.snapshot(req.roots);
        let plan = self.scope.plan(&snapshot);
        let Some(told) = named(req, Some(fresh), &self.read, &plan)? else {
            return Err(test_news::changed());
        };
        let (files, failed) = report(&plan)?;
        let report = context::Report {
            transitions: true,
            failed,
            side: false,
            files: &files,
        };
        let mut context = ext.delivery(
            tx,
            req.pin,
            &self.status,
            Some(fresh),
            req.display,
            (req.event, report),
        )?;
        let warning = self.projection.warning.as_ref();
        scope::guard_told(tx, req, &mut context, warning.and_then(|(_, p)| p.as_ref()))?;
        self.projection.context = context;
        self.told = Some(told);
        Ok(())
    }
}
