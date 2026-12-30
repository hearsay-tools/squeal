//! What each worktree published last, to leave a shared list to the peer that
//! wrote it (032-1221). There is one list per test file for all worktrees. At
//! different commits they took every list from each other at each listing.
//!
//! This is only about who writes. It never makes a reader trust a list: that
//! needs the writer in the row and its key, in the reader's own transaction.
//! Losing it costs one more take. Holding what was rolled back would keep a
//! changed list away, so that part goes with the connection.
//! Only a conditional job that gives up is rolled back on a connection that
//! stays (`writer::Job::conditional`), and a publication is never one.
use super::{File, Inventory, TestFileRef, mirror::Walk};
use crate::sql_budget::HOOKS_READ;
use rusqlite::{Result, Transaction};
use squeal_keys::digest::sha256;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

/// A worktree in use gets the proof of all its files back this often at most.
const AGAIN_MS: i64 = 10 * 60 * 1000;

thread_local! {
    static OWN: RefCell<HashMap<String, Rc<RefCell<Own>>>> = RefCell::default();
    static UNBOUND: RefCell<Unbound> = RefCell::default();
}

/// The last write of a list that is bound to no walk, or of a file without a
/// key. The binding tells the key of every other write, so only these are here.
#[derive(Clone, Debug)]
pub(super) struct Write {
    pub by: Rc<str>,
    pub at: i64,
    /// Of its writer, as it said with that list.
    pub key: Option<String>,
}

/// `fresh`: of the last transaction, as in `Own`.
#[derive(Default)]
struct Unbound {
    files: HashMap<TestFileRef, Write>,
    fresh: Vec<(TestFileRef, Write)>,
}
#[cfg(test)]
thread_local! {
    pub(super) static LIMITS: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new(HOOKS_READ) };
}

/// Of all that a publication says of one file.
pub(super) type Said = [u8; 32];

/// What moves when somebody works in a worktree: its revision, the last hook
/// of a session there, and HEAD without another content.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Work(i64, i64, Option<String>);

#[derive(Default)]
pub(super) struct Own {
    files: HashMap<TestFileRef, Said>,
    /// When it last took all its lists, and after which work.
    all: Option<(i64, Work)>,
    /// Of the last transaction. The next one on this connection proves that it
    /// was committed.
    fresh: Vec<(TestFileRef, Said)>,
    fresh_all: Option<(i64, Work)>,
}

/// One publication's view of it.
pub(super) struct Published {
    by: Rc<str>,
    own: Rc<RefCell<Own>>,
    at: i64,
    work: Work,
    /// Take the lists of peers too.
    all: bool,
    /// The paths that are a test file of more than one project here.
    several: HashSet<String>,
}

/// For each new writer connection: the last transaction may be rolled back.
pub(super) fn forget() {
    OWN.with_borrow(|all| {
        for own in all.values() {
            let mut own = own.borrow_mut();
            own.fresh.clear();
            own.fresh_all = None;
        }
    });
    UNBOUND.with_borrow_mut(|unbound| unbound.fresh.clear());
}

/// A removed worktree. Another one can come to the same path.
pub(crate) fn gone(worktree: &str) {
    OWN.with_borrow_mut(|all| all.remove(worktree));
}

#[cfg(test)]
pub(super) fn clear() {
    OWN.take();
    UNBOUND.take();
}

impl Published {
    pub fn of(tx: &Transaction<'_>, inv: &Inventory) -> Result<Self> {
        let of = (inv.worktree.as_str(), inv.revision, inv.at);
        Self::new(tx, of, inv.files.keys(), all_read(inv))
    }

    /// `all`: take the lists of peers in any case.
    pub fn new<'a>(
        tx: &Transaction<'_>,
        (by, revision, now): (&str, i64, i64),
        files: impl Iterator<Item = &'a TestFileRef>,
        all: bool,
    ) -> Result<Self> {
        let work = tx.query_row(
            "SELECT coalesce((SELECT max(max(last_seen_at,coalesce(last_delivered_at,0)))
                 FROM consumers WHERE worktree_id=?1),0),
                 (SELECT value FROM meta WHERE key='head-move.'||?1)",
            [by],
            |r| Ok(Work(revision, r.get(0)?, r.get(1)?)),
        )?;
        let own = OWN.with_borrow_mut(|all| all.entry(by.to_owned()).or_default().clone());
        UNBOUND.with_borrow_mut(|unbound| {
            let fresh = std::mem::take(&mut unbound.fresh);
            unbound.files.extend(fresh);
        });
        let all = {
            let mut own = own.borrow_mut();
            let fresh = std::mem::take(&mut own.fresh);
            own.files.extend(fresh);
            if let Some(all) = own.fresh_all.take() {
                own.all = Some(all);
            }
            all || own.all.as_ref().is_none_or(|(at, before)| {
                // A clock that was set back must not hold this up.
                *before != work && !(*at..at + AGAIN_MS).contains(&now)
            })
        };
        let files: Vec<&TestFileRef> = files.collect();
        let several = several(own.borrow().files.keys().chain(files.iter().copied()));
        Ok(Self {
            by: by.into(),
            several,
            own,
            at: now,
            work,
            all,
        })
    }

    /// It has nothing new to say of this file, and may leave it to a peer. Not
    /// a file of several projects: the engine names the readers of a source by
    /// path, and `status` tells by the lists which of the projects is meant.
    pub fn stands(&self, file: &TestFileRef, said: &Said) -> bool {
        !self.all
            && !self.several.contains(&file.path)
            && self.own.borrow().files.get(file) == Some(said)
    }

    /// The last write that no binding tells of. The stored list can be that one
    /// still, of a peer or of this worktree.
    pub fn unbound(&self, file: &TestFileRef) -> Option<Write> {
        UNBOUND.with_borrow(|unbound| unbound.files.get(file).cloned())
    }

    /// This worktree wrote the list now, bound to a walk or not.
    pub fn wrote(&self, file: &TestFileRef, bound: bool, key: Option<&str>) {
        UNBOUND.with_borrow_mut(|unbound| {
            unbound.files.remove(file);
            if !bound {
                let (by, at, key) = (self.by.clone(), self.at, key.map(str::to_owned));
                unbound.fresh.push((file.clone(), Write { by, at, key }));
            }
        });
    }

    /// The stored list counts for this worktree at its key.
    pub fn counts(&self, file: &TestFileRef, said: Said) {
        let mut own = self.own.borrow_mut();
        if own.files.get(file) != Some(&said) {
            // Until the commit is proven, neither the old nor the new one.
            own.files.remove(file);
            own.fresh.push((file.clone(), said));
        }
    }

    /// After all files of a full publication.
    pub fn whole(self, files: &HashMap<TestFileRef, File>) {
        let mut own = self.own.borrow_mut();
        own.files.retain(|file, _| files.contains_key(file));
        if self.all {
            own.fresh_all = Some((self.at, self.work));
        }
    }
}

fn several<'a>(files: impl Iterator<Item = &'a TestFileRef>) -> HashSet<String> {
    let (mut project, mut several) = (HashMap::new(), HashSet::new());
    for file in files {
        if **project.entry(&*file.path).or_insert(&*file.project) != *file.project {
            several.insert(file.path.clone());
        }
    }
    several
}

/// Some hooks need the proof of all files, and read no more than this. They have
/// it as long as nobody else lists, so each listing takes all, as it ever did.
fn all_read(inv: &Inventory) -> bool {
    #[cfg(not(test))]
    let limits = HOOKS_READ;
    #[cfg(test)]
    let limits = LIMITS.get();
    let mut left = Some(limits);
    for row in inv.files.values() {
        let Some((bytes, names)) = left else { break };
        let (b, n) = row.paths.size();
        left = bytes.checked_sub(b).zip(names.checked_sub(n));
    }
    !inv.partial && left.is_some()
}

pub(super) fn said(row: &File, walk: Option<&Walk>) -> Said {
    let mut text = Vec::with_capacity(256);
    let walk = walk.map_or(["", ""], |w| [&w.environment, &w.hash]);
    for part in [row.key.as_deref().unwrap_or_default(), walk[0], walk[1]] {
        text.extend_from_slice(part.as_bytes());
        text.push(0);
    }
    text.push(row.has_view.into());
    sha256(&[&text, &row.paths.sum()])
}
