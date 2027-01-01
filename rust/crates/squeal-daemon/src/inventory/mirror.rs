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
use squeal_keys::digest::sha256;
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
}

/// For each new writer connection.
pub(crate) fn forget() {
    MIRROR.take();
    super::own::forget();
}

#[derive(Default)]
pub(super) struct Mirror {
    seen: Option<(i64, Option<String>)>,
    pub files: HashMap<TestFileRef, Shared>,
    pub walks: Walks,
    /// Exact walk candidates. Only the store can prove a key is unused.
    pub loose: HashSet<(TestFileRef, String)>,
}

/// Which graph the store has at the key of a file, of every worktree and not
/// only of the one that wrote the list (032-1268). The stored row is long, and
/// SQLite reads a dozen of them to find one: that table has its rows in the
/// tree of its keys. A stored walk never changes, it only goes (`pruned`).
#[derive(Default)]
pub(super) struct Walks {
    stored: HashMap<Sum, Sum>,
    /// Graphs that another one had the key before.
    others: HashMap<Sum, Vec<Sum>>,
}
/// Half a digest. 32 worktrees with 2,600 files each need 4 MB.
type Sum = [u8; 16];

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

fn place(file: &TestFileRef, key: &str) -> Sum {
    sum([&file.project, &file.path, key])
}
fn graph(walk: &Walk) -> Sum {
    sum(["", &walk.environment, &walk.hash])
}
fn sum(parts: [&str; 3]) -> Sum {
    *sha256(&[parts.join("\0").as_bytes()])
        .first_chunk()
        .unwrap()
}

impl Walks {
    /// Whether the store has exactly this walk, if it was asked before.
    pub fn holds(&self, file: &TestFileRef, walk: &Walk) -> Option<bool> {
        let (place, graph) = (place(file, &walk.key), graph(walk));
        if self.stored.get(&place) == Some(&graph) {
            return Some(true);
        }
        let others = self.others.get(&place);
        others.is_some_and(|o| o.contains(&graph)).then_some(false)
    }
    pub fn answer(&mut self, file: &TestFileRef, walk: &Walk, holds: bool) {
        let (place, graph) = (place(file, &walk.key), graph(walk));
        if holds {
            self.stored.insert(place, graph);
        } else {
            self.others.entry(place).or_default().push(graph);
        }
    }
    fn gone(&mut self, file: &TestFileRef, key: &str) {
        let place = place(file, key);
        self.stored.remove(&place);
        self.others.remove(&place);
    }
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
        self.walks.gone(file, key);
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
