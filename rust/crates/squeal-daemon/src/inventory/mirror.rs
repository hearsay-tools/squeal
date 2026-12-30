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
//! `forget`. The sweep clock is not evidence. It outlives the connection.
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
    static SWEPT: RefCell<HashMap<String, Instant>> = RefCell::default();
    static MIRROR: RefCell<Mirror> = RefCell::default();
    static OWN: RefCell<HashMap<String, Own>> = RefCell::default();
}

/// For each new writer connection.
pub(crate) fn forget() {
    MIRROR.take();
    OWN.take();
}

/// What each worktree published last for a file, when the shared list counted
/// for it (032-1221). It outlives the mirror: it only says that a worktree has
/// nothing new to tell, never what the store holds.
pub(super) type Own = HashMap<TestFileRef, [u8; 32]>;

pub(super) fn own(worktree: &str) -> Own {
    OWN.with_borrow_mut(|all| all.remove(worktree).unwrap_or_default())
}
pub(super) fn keep_own(worktree: &str, own: Own) {
    OWN.with_borrow_mut(|all| all.insert(worktree.into(), own));
}

#[derive(Default)]
pub(super) struct Mirror {
    seen: Option<(i64, Option<String>)>,
    pub files: HashMap<TestFileRef, Shared>,
    /// Exact walk candidates. Only the store can prove a key is unused.
    pub loose: HashSet<(TestFileRef, String)>,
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
        for file in files {
            self.moved(file, None, None);
        }
    }

    /// A withdrawal leaves a NULL in membership. Try the last shared walk
    /// instead. If that too is gone, leave the orphan for the whole pass.
    pub fn moved(&mut self, file: &TestFileRef, old: Option<&str>, new: Option<&str>) {
        let key = old.or_else(|| Some(self.files.get(file)?.walk.as_ref()?.key.as_str()));
        if let Some(key) = key
            && Some(key) != new
        {
            self.loose.insert((file.clone(), key.to_owned()));
        }
    }
    pub fn pruned(&mut self, file: &TestFileRef, key: &str) {
        if let Some(shared) = self.files.get_mut(file)
            && shared.walk.as_ref().is_some_and(|w| w.key == key)
        {
            shared.walk = None;
        }
    }
}

/// Reserve when scheduling, not at the last slice: several journals can
/// publish before the first one's low-priority job gets to run.
pub(super) fn reserve(project: &str) -> bool {
    SWEPT.with_borrow_mut(|swept| {
        if swept.get(project).is_some_and(|at| at.elapsed() < WHOLE) {
            return false;
        }
        swept.insert(project.into(), Instant::now());
        true
    })
}

#[cfg(test)]
pub(super) fn age() {
    SWEPT.with_borrow_mut(|s| s.values_mut().for_each(|at| *at -= WHOLE));
}
#[cfg(test)]
type State = (Mirror, HashMap<String, Instant>);
#[cfg(test)]
pub(super) fn swap((mirror, swept): State) -> State {
    (MIRROR.replace(mirror), SWEPT.replace(swept))
}
