use super::{Ledger, PathId, TestFileRef, Value};
use crate::{
    keying::{FileKey, NO_HEAD},
    listing::{Own, Stamp, Unmoved},
    revision::Content,
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::Arc,
};

type ListingRead = (Option<PathId>, String);

/// Supplied only by the key index, never by a runner report. None names root.
#[derive(Default)]
pub(super) struct Listings {
    epoch: u64,
    unmoved: bool,
    reads: Vec<ListingRead>,
    trees: Vec<Option<PathId>>,
    /// The names in the worktree itself, whether or not the key has them.
    pub top: Stamp,
    topped: bool,
}

impl Listings {
    fn of(epoch: u64, key: &FileKey) -> Self {
        Self {
            epoch,
            unmoved: false,
            reads: key.listings.clone(),
            trees: key.trees.clone(),
            top: Stamp::default(),
            topped: key.top.is_some(),
        }
    }

    /// No look has found these names moved since the run began.
    fn same_top(&self, now: &Self) -> bool {
        self.top.names.is_some() && self.top == now.top
    }

    /// The directories that `now` does not hold as they were.
    pub(super) fn moved<'a>(
        &'a self,
        now: &'a [(Option<PathId>, String)],
    ) -> impl Iterator<Item = Option<PathId>> + 'a {
        let moved = self.reads.iter().filter(|read| !now.contains(read));
        moved.map(|(dir, _)| *dir)
    }

    /// The directories that only `now` holds, if it holds all of these as they
    /// were. None if it does not.
    fn added<'a>(&'a self, now: &'a Self) -> Option<Vec<&'a ListingRead>> {
        let old: HashSet<_> = self.reads.iter().collect();
        let new: HashSet<_> = now.reads.iter().collect();
        let held = self.trees.iter().all(|dir| now.trees.contains(dir));
        (held && old.is_subset(&new)).then(|| new.difference(&old).copied().collect())
    }

    /// `covers`, for a recursive read: each directory it can reach was
    /// listed at both ends, and all of them the same (032-530).
    pub(super) fn covers_tree(&self, now: &Self, ledger: &Ledger, start: u64, dir: &str) -> bool {
        self.covers(now, ledger, start, dir) && self.reads == now.reads && {
            let dir = ledger.paths().lookup(dir.as_bytes());
            self.trees.contains(&dir) && now.trees.contains(&dir)
        }
    }

    /// Is this bare directory in the key at both ends of the run? A
    /// completion pass must lie between them: it either advanced the epoch
    /// or found nothing to accept.
    pub(super) fn covers(&self, now: &Self, ledger: &Ledger, start: u64, dir: &str) -> bool {
        let passed = now.epoch > start || now.unmoved;
        if self.epoch != start || !passed || now.epoch != ledger.epoch() {
            return false;
        }
        if dir.is_empty() && self.same_top(now) {
            return true;
        }
        let dir = match dir {
            "" => None,
            name => match ledger.paths().lookup(name.as_bytes()) {
                Some(id) => Some(id),
                None => return false,
            },
        };
        self.reads
            .iter()
            .any(|entry| entry.0 == dir && now.reads.contains(entry))
    }
}

/// What a key holds beside contents and listings. None: supplied without a
/// key index, so two different keys cannot be compared.
type Facts = Option<[String; 4]>;

fn facts(environment: &str, key: &FileKey) -> Facts {
    let facts = [environment, &key.dependencies, &key.runtime, &key.loose];
    Some(facts.map(str::to_owned))
}

/// What a run read that its key did not hold.
pub(super) struct Grown<'a> {
    pub files: Vec<PathId>,
    /// None names the root.
    pub folders: Vec<&'a ListingRead>,
}

// `createdByRun` is not part of the stored key. A flip still invalidates a run.
#[derive(Default, PartialEq)]
pub(super) struct Runtime {
    pub excluded: Vec<PathId>,
    pub created: Vec<PathId>,
}

/// What `HEAD` said where the run took place, each time that it looked.
fn heads(row: &Value) -> impl Iterator<Item = &str> {
    let heads = row["gitLook"]["heads"].as_array();
    heads.into_iter().flatten().filter_map(Value::as_str)
}

pub struct Selection {
    pub(super) file: TestFileRef,
    pub(crate) allow_empty: bool,
    pub(super) key: String,
    pub(super) inputs: Vec<PathId>,
    facts: Facts,
    pub(super) runtime: Runtime,
    pub(super) remote: Option<String>,
    /// It can keep no result, and its own file need not be in the ledger.
    pub(super) outside: bool,
    pub(super) listings: Listings,
    /// Reported paths the run made and removed, verified or did not find.
    pub(super) scratch: HashSet<String>,
    /// What is an input for them (`Own::input`).
    folders: HashSet<String>,
    /// Those of which something is left, with what is left.
    pub(super) left: HashMap<String, Own>,
    /// Reported paths that are as they were at launch.
    pub(super) unmoved: Unmoved,
    /// See `Report::never`.
    pub(super) never: HashSet<PathId>,
    /// The key names the worktree's `.git`.
    git: bool,
    /// What `HEAD` says, if the key has that too.
    head: Option<Arc<str>>,
}

impl Selection {
    /// Look now, not earlier: a run can leave what it made behind.
    pub(super) fn settle_scratch(&mut self, root: &Path, ledger: &Ledger) {
        self.unmoved.settle(root);
        let paths = std::mem::take(&mut self.left);
        for (path, own) in paths {
            // Of a run elsewhere only its key can say that it looked for `input`.
            let id = |p: &String| ledger.paths().lookup(p.as_bytes());
            let held = |p| id(p).is_some_and(|id| self.inputs.contains(&id));
            if own.asked && self.remote.is_some() && !own.input.as_ref().is_none_or(held) {
                continue;
            }
            if own.may_stay || crate::listing::gone(root, &own.top) {
                self.folders.extend(own.input.filter(|_| !own.asked));
                self.scratch.insert(path);
            } else {
                self.left.insert(path, own);
            }
        }
    }

    /// The run's own names among the inputs, and those for them. They may have
    /// come and gone while it lasted.
    pub(super) fn own(&self, ledger: &Ledger) -> HashSet<PathId> {
        let names = self.scratch.iter().chain(&self.folders);
        let ids = names.filter_map(|p| ledger.paths().lookup(p.as_bytes()));
        ids.filter(|&id| ledger.hash(id) == Content::Absent)
            .collect()
    }

    /// The names that nothing had while the run lasted, as the folder or the
    /// watch says. The ledger has looked at them only since.
    pub(super) fn absent(&self, ledger: &Ledger) -> HashSet<PathId> {
        let names = self.unmoved.absent.keys();
        let ids = names.filter_map(|p| ledger.paths().lookup(p.as_bytes()));
        ids.filter(|&id| ledger.hash(id) == Content::Absent)
            .chain(self.never.iter().copied())
            .collect()
    }

    /// `path` is the worktree's `.git`, and the run that reports `row` asked for
    /// no more than the key says of it: that it is there, and its kind, or also
    /// what is in it (`saw_head`). No path id stands for it.
    pub(super) fn names_git(&self, path: &str, row: &Value) -> bool {
        let kind = row["gitKind"].as_bool() == Some(true);
        self.git && path == ".git" && (kind || self.saw_head(row))
    }

    /// The run looked into `.git`, and the `HEAD` that stood there was all the
    /// time the one of the key (032-1021).
    pub(super) fn saw_head(&self, row: &Value) -> bool {
        let mut heads = heads(row).peekable();
        self.unmoved.git.is_some()
            && self.head.is_some()
            && heads.peek().is_some()
            && heads.all(|head| Some(head) == self.head.as_deref())
    }

    /// Why that is not so, though the key has it.
    pub(super) fn other_head(&self, row: &Value) -> Option<&'static str> {
        let own = self.head.as_deref()?;
        if row.get("gitLook").is_none() || self.saw_head(row) {
            return None;
        }
        let heads: Vec<_> = heads(row).collect();
        let branch = |head: &str| head.starts_with("ref:");
        Some(match heads[..] {
            [there] if there != own && self.remote.is_some() => {
                if there == NO_HEAD {
                    "looked into .git, and the test machine has no repository there"
                } else if branch(there) || branch(own) {
                    "looked into .git, and the test machine has another branch checked out"
                } else {
                    "looked into .git, and the test machine has another commit checked out"
                }
            }
            _ => "looked into .git while HEAD moved",
        })
    }

    /// What `now` holds beyond this selection, if the two keys can differ only
    /// in the files and folders they name. That can be nothing: a file of the
    /// project is an input of each test, and a test that reads it names it too.
    pub(super) fn grown<'a>(&'a self, now: &'a Current) -> Option<Grown<'a>> {
        let same = self.facts.is_some()
            && self.facts == now.facts
            && (!now.listings.topped || self.listings.same_top(&now.listings));
        let folders = self.listings.added(&now.listings)?;
        // A guest can gain a flat listing, never a new recursive walk.
        if now.remote.is_some() && !folders.is_empty() && self.listings.trees != now.listings.trees
        {
            return None;
        }
        let inputs: HashSet<_> = now.inputs.iter().collect();
        if !same || !self.inputs.iter().all(|p| inputs.contains(p)) {
            return None;
        }
        let held: HashSet<_> = self.inputs.iter().collect();
        let new = now.inputs.iter().filter(|p| !held.contains(p));
        Some(Grown {
            files: new.copied().collect(),
            folders,
        })
    }

    /// Judge the run as one of the key of `now`. Returns what it was before.
    pub(super) fn grow(&mut self, now: &Current) -> (Vec<PathId>, Listings) {
        let listings = Listings {
            epoch: self.listings.epoch,
            unmoved: self.listings.unmoved,
            reads: now.listings.reads.clone(),
            trees: now.listings.trees.clone(),
            top: self.listings.top.clone(),
            topped: now.listings.topped,
        };
        (
            std::mem::replace(&mut self.inputs, now.inputs.clone()),
            std::mem::replace(&mut self.listings, listings),
        )
    }

    /// All regular and absent file inputs of the key, including the test.
    pub fn new(file: TestFileRef, key: impl Into<String>, inputs: Vec<PathId>) -> Self {
        Self {
            file,
            allow_empty: true,
            key: key.into(),
            inputs,
            facts: None,
            runtime: Runtime::default(),
            remote: None,
            outside: false,
            listings: Listings::default(),
            scratch: HashSet::new(),
            folders: HashSet::new(),
            left: HashMap::new(),
            unmoved: Unmoved::default(),
            never: HashSet::new(),
            git: false,
            head: None,
        }
    }

    pub(crate) fn with_key(mut self, epoch: u64, environment: &str, key: &FileKey) -> Self {
        self.listings = Listings::of(epoch, key);
        self.git = key.git;
        self.head.clone_from(&key.head);
        self.facts = facts(environment, key);
        self.runtime.excluded.clone_from(&key.excluded);
        self.runtime.created.clone_from(&key.created);
        self.outside = key.outside.is_some();
        self
    }

    /// The names in the worktree itself as the last look found them
    /// (`Listing::top`), whether or not the key has them.
    pub fn with_top(mut self, top: &Stamp) -> Self {
        self.listings.top = top.clone();
        self
    }

    pub fn on_remote(mut self, machine: impl Into<String>) -> Self {
        self.remote = Some(machine.into());
        self
    }
}

/// The independently revalidated key. None at the call site means no proof.
pub struct Current {
    pub(crate) loaded: Vec<PathId>,
    pub(super) unmade: Vec<PathId>,
    pub(super) guest: bool,
    pub(super) key: String,
    pub(super) inputs: Vec<PathId>,
    facts: Facts,
    pub(super) runtime: Runtime,
    pub(super) remote: Option<String>,
    /// It keeps no result.
    pub(super) outside: bool,
    /// Which of its inputs are held as absent though they can exist, as a name
    /// behind a link: a look at the disk that finds one is no move of it.
    pub(super) beyond: Vec<PathId>,
    pub(super) listings: Listings,
}

impl Current {
    pub fn local(key: impl Into<String>) -> Self {
        Self {
            loaded: vec![],
            unmade: vec![],
            guest: false,
            key: key.into(),
            inputs: vec![],
            facts: None,
            runtime: Runtime::default(),
            remote: None,
            outside: false,
            beyond: vec![],
            listings: Listings::default(),
        }
    }

    pub(crate) fn beyond(mut self, beyond: impl Fn(&PathId) -> bool) -> Self {
        self.beyond = self.inputs.iter().copied().filter(beyond).collect();
        self
    }

    pub(crate) fn with_key(mut self, epoch: u64, environment: &str, key: &FileKey) -> Self {
        self.outside = key.outside.is_some();
        self.inputs = key.inputs.clone();
        if !self.guest {
            self.unmade.clone_from(&key.unmade);
        }
        self.listings = Listings::of(epoch, key);
        self.facts = facts(environment, key);
        self.runtime.excluded.clone_from(&key.excluded);
        self.runtime.created.clone_from(&key.created);
        self
    }

    /// The names in the worktree itself as the last look found them
    /// (`Listing::top`), whether or not the key has them.
    pub fn with_top(mut self, top: &Stamp) -> Self {
        self.listings.top = top.clone();
        self
    }

    /// Only a run of this very key counts.
    pub(crate) fn exact(mut self) -> Self {
        self.facts = None;
        self
    }

    /// Only after a full completion pass that moved nothing, so was not
    /// accepted and left the selection's epoch in place.
    pub(crate) fn unmoved(mut self) -> Self {
        self.listings.unmoved = true;
        self
    }

    /// Only after independent proof of the executed tree, runtime and declared
    /// inputs on this machine. A host's `remote` field is NOT such proof.
    pub fn verified_remote(key: impl Into<String>, machine: impl Into<String>) -> Self {
        Self {
            guest: true,
            ..Self::local(key).on_remote(machine)
        }
    }

    /// `verified_remote`, needing the same proof, that keeps the listings.
    pub(crate) fn on_remote(mut self, machine: impl Into<String>) -> Self {
        self.remote = Some(machine.into());
        self
    }
}

#[derive(Clone, Copy)]
pub enum Completion<'a> {
    Report(&'a Value),
    Cancelled(Option<&'a Value>),
    TimedOut(Option<&'a Value>),
    Lost,
    NotStarted,
}
