//! 003-52: a runner that fails is on record before anything reads the failure
//! from this owner. The inventory that lists it again clears the record.
use super::*;
use crate::{
    inventory::withheld::Failed,
    journal::queue::Request,
    results,
    writer::{Effect, Job, Priority},
};

#[derive(Default)]
pub(super) struct Record(Failed);

impl Record {
    pub fn tick(&mut self, owner: &Owner, e: &WorktreeEngine) -> io::Result<()> {
        if e.control().failed_runners == 0 {
            self.0 = Failed::default();
            return Ok(());
        }
        let failed = Failed::of(e);
        if failed == self.0 {
            return Ok(());
        }
        store(owner, failed.clone(), Some(e.control().revision))?;
        self.0 = failed;
        Ok(())
    }
}

/// What a runner said for the user: a line in status.
pub(super) fn note(owner: &Owner, e: &mut WorktreeEngine) -> io::Result<()> {
    for said in e.take_remarks() {
        let note = notes::add(&owner.id, &said, Some("runner"), None, None)?;
        Request::new(note).wait(&owner.pool.writer)?;
    }
    Ok(())
}

fn store(owner: &Owner, row: Failed, revision: Option<i64>) -> io::Result<()> {
    let id = owner.id.clone();
    let job = Job::new(id.clone(), Priority::Ledger, move |tx| {
        let last = "SELECT COALESCE(max(number),0) FROM revisions WHERE worktree_id=?";
        let revision = match revision {
            Some(n) => n,
            None => tx.query_row(last, [&id], |r| r.get(0))?,
        };
        let withdrawn = row.apply(tx, &id, revision)?;
        results::reclassify_files(tx, &id, &[], &withdrawn)
    });
    Request::new(job.declared(|| Effect::Worktree)).wait(&owner.pool.writer)
}

/// Why this owner ended without an engine or with a broken one (032-546). The
/// next hook starts another, which can fail the same way, so status names the
/// reason until an inventory of this worktree clears the record.
pub(in crate::registration) fn record_ended(owner: &Owner, e: &io::Error) -> io::Result<()> {
    store(owner, Failed::ended(e), None)
}

impl Driver {
    /// No runner is left, so no publication can answer this call. It ends
    /// after one whole discovery, and never as a proof.
    pub(super) fn listing_failed(&self, j: &Journal, due: u64) -> bool {
        let e = j.engine();
        e.listing_failures() >= due && e.control().problem.is_some()
    }
    pub(super) fn end_unlisted(
        &mut self,
        j: &mut Journal,
        pool: &Pool,
        analysis: &mut analysis::Analysis,
    ) {
        let Some(Refresh { call, .. }) = self.refresh.take() else {
            return;
        };
        let reply = match &call.command {
            // The observation says that it is not ready, and why.
            Command::Refresh(_) if call.project || j.engine().missing_install().is_some() => {
                Ok(self.snapshot(j.engine(), pool, &call))
            }
            Command::Checkpoint(q) => analysis
                .checkpoint(pool, j.engine_mut(), q, &self.counters, call.deadline)
                .map(Response::Checkpoint),
            _ => Err(io::ErrorKind::WouldBlock.into()),
        };
        let _ = call.reply.try_send(reply);
    }
}
