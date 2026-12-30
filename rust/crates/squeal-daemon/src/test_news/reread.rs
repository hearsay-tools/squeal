//! For the tests of the journal: what a hook's next read of a worktree costs.
use super::{Budget, cache::Base};
use crate::{consumers::Key, scratch::Scratch, writer};
use rusqlite::{Result, Transaction};
use std::{collections::BTreeSet, io, sync::Arc};

/// The files that it reads again, or `None` for all. It must equal a read of
/// all, and is kept for the next one.
pub fn reread(scratch: &Scratch, worktree: &str) -> io::Result<Option<BTreeSet<String>>> {
    writer::snapshot(scratch, squeal_store::StoreKind::Main, |tx| {
        read(tx, worktree)
    })
}

fn read(tx: &Transaction<'_>, worktree: &str) -> Result<Option<BTreeSet<String>>> {
    let key = Key::new(worktree, "session", "main")?;
    let epoch = writer::epoch(tx).expect("a snapshot of a store with a writer");
    let seed = epoch.images.seed(worktree, epoch.commit);
    let base = Arc::new(Base::load(tx, &key, seed.as_ref())?);
    let whole = Base::load(tx, &key, None)?;
    assert_eq!(
        digest(&base)?,
        digest(&whole)?,
        "the kept copy is not the store"
    );
    epoch.images.keep(worktree, epoch.commit, &base);
    Ok(seed.map(|seed| seed.dirty.into_iter().map(|file| file.path).collect()))
}

/// As a guard has it: every column of every row, in order.
fn digest(base: &Base) -> Result<[u8; 32]> {
    let mut budget = Budget::default();
    for saved in &base.records {
        saved.0.replay(&mut budget, None)?;
    }
    for witness in &base.witnesses {
        witness.replay(&mut budget, base.revision)?;
    }
    Ok(budget.finish())
}
