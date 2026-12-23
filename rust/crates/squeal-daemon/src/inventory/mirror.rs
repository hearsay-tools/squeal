//! What this process knows of the shared rows, to leave out what cannot have
//! moved (032-554). One on each writer thread, for its store. It counts only
//! while both of these agree inside the write transaction:
//!
//! - `PRAGMA data_version` of the one writer connection is as after the last
//!   job here: no other connection, of any process, committed since;
//! - `closure-writes` is as after that job. The store's own triggers put a
//!   random value there on each write of `test_files`, by any release.
//!
//! This connection writes the walks and the lists only in this directory
//! (`tests/mirror.rs` checks the sources). Each such job takes the mirror
//! first and keeps it at its end, so an error in between loses it. A failed
//! commit or a rollback ends the connection, and a new one starts with
//! `forget`. Without a mirror a publication and its sweep look at every row.
use super::TestFileRef;
use rusqlite::{OptionalExtension, Result, Transaction};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::Arc,
    time::{Duration, Instant},
};

/// A whole sweep reads every stored walk. It finds those that lost their last
/// key without a publication, such as in a worktree that ended.
const WHOLE: Duration = Duration::from_mins(10);

thread_local! {
    static MIRROR: RefCell<Mirror> = RefCell::default();
}

/// For each new writer connection.
pub(crate) fn forget() {
    MIRROR.take();
}

#[derive(Default)]
pub(super) struct Mirror {
    seen: Option<(i64, Option<String>)>,
    pub files: HashMap<TestFileRef, Shared>,
    /// Files that can have a walk without a key.
    pub loose: HashSet<TestFileRef>,
    /// When all walks of a project were last looked at.
    swept: HashMap<String, Instant>,
}

/// What the store holds for one test file, as it was last written here.
#[derive(Eq, PartialEq)]
pub(super) struct Shared {
    /// Of the text in `test_files`.
    pub list: [u8; 32],
    /// The producer of that list, if this process knows it.
    pub by: Option<Arc<str>>,
    /// A row of `test_file_imports`.
    pub walk: Option<Walk>,
    /// Whether the list is bound to `walk`.
    pub bound: bool,
}

/// One packer makes all walks, so equal hashes are equal bytes.
#[derive(Eq, PartialEq)]
pub(super) struct Walk {
    pub key: String,
    pub environment: String,
    pub hash: String,
}

fn seen(tx: &Transaction<'_>) -> Result<(i64, Option<String>)> {
    let version = tx.query_row("PRAGMA main.data_version", [], |r| r.get(0))?;
    let sql = "SELECT value FROM meta WHERE key='closure-writes'";
    let nonce = tx.query_row(sql, [], |r| r.get(0)).optional()?;
    Ok((version, nonce))
}

impl Mirror {
    /// Empty if anything can have moved. `keep` it at the end of the job.
    pub fn take(tx: &Transaction<'_>) -> Result<Self> {
        let now = Some(seen(tx)?);
        let mirror = MIRROR.take();
        Ok(if mirror.seen == now {
            mirror
        } else {
            Self::default()
        })
    }
    pub fn keep(mut self, tx: &Transaction<'_>) -> Result<()> {
        self.seen = Some(seen(tx)?);
        MIRROR.set(self);
        Ok(())
    }

    pub fn loosen(&mut self, files: &[TestFileRef]) {
        self.loose.extend(files.iter().cloned());
    }
    pub fn pruned(&mut self, file: &TestFileRef, key: &str) {
        if let Some(shared) = self.files.get_mut(file)
            && shared.walk.as_ref().is_some_and(|w| w.key == key)
        {
            shared.walk = None;
        }
    }
    pub fn sweep_whole(&mut self) {
        self.swept.clear();
    }
    pub fn swept(&mut self, project: &str) {
        self.swept.insert(project.into(), Instant::now());
    }
    pub fn needs_sweep(&self, project: &str) -> bool {
        self.swept.get(project).is_none_or(|t| t.elapsed() >= WHOLE)
    }
}

#[cfg(test)]
pub(super) fn age() {
    MIRROR.with_borrow_mut(|m| m.swept.values_mut().for_each(|at| *at -= WHOLE));
}
#[cfg(test)]
pub(super) fn swap(mirror: Mirror) -> Mirror {
    MIRROR.replace(mirror)
}
