//! `Write::Kept`: the store holds these keys again (032-1220). The news that
//! took them names nothing that is here, so there is no inventory to write,
//! only the names in the lists of these files.
use super::{Journal, batch::Commit, shared};
use crate::{
    inventory, ledger, results,
    writer::{Effect, Job, Priority},
};
use squeal_engine::{assembly::Stands, keying::Index};
use squeal_store::repos::TestFileRef;
use std::{io, sync::Arc};

/// Files that stay without a key.
pub(super) enum Left {
    /// There is newer news of them. The journal reads it right after this write.
    Newer(Vec<TestFileRef>),
    /// One of the names came meanwhile, or an edit.
    Moved(Vec<TestFileRef>),
}

impl Journal {
    pub(super) fn keep(
        &self,
        index: &Index,
        files: &[Stands],
        at: i64,
    ) -> io::Result<Job<Commit>> {
        let engine = &self.engine;
        let id = engine.worktree().to_owned();
        let made = &mut self.made.borrow_mut();
        let kept = inventory::kept::Kept::capture(engine, index, files, at, made)?;
        // A restart looks for the new names too, before it trusts a key.
        let inputs = engine.inventory_inputs()?;
        let exact = ledger::Inventory::capture(&self.cursor, engine.ledger(), inputs);
        let exact = exact.map_err(io::Error::other)?;
        let stands = engine.kept_stands();
        let (applied, origin) = (self.stamp, self.origin.clone());
        Ok(Job::with_history(
            id.clone(),
            Priority::Reconcile,
            move |tx, proof| {
                let cursor = Some(ledger::replace_exact(tx, &exact)?);
                if !stands() {
                    let commit = Commit {
                        cursor,
                        left: Some(Left::Moved(kept.files().cloned().collect())),
                        ..Default::default()
                    };
                    return Ok((commit, Effect::Unchanged));
                }
                let history = proof.history.filter(|h| Arc::ptr_eq(&origin, &h.origin));
                let newer = shared::newer_of(tx, kept.keyed(), applied, history)?;
                let back = kept.write(tx, &newer)?;
                let effect = if proof.verified {
                    results::reclassify_files(tx, &id, &[], &back)?;
                    Effect::Files {
                        dirty: back,
                        inventory: None,
                    }
                } else {
                    results::reclassify(tx, &id, &[])?;
                    Effect::Verified
                };
                let commit = Commit {
                    cursor,
                    left: (!newer.is_empty()).then_some(Left::Newer(newer)),
                    ..Default::default()
                };
                Ok((commit, effect))
            },
        ))
    }
}
