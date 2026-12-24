use super::{Frame, Ledger, PathId, TestFileRef, Value};
use crate::keying::FileKey;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

/// Supplied only by the key index, never by a runner report. None names root.
#[derive(Default)]
pub(super) struct Listings {
    epoch: u64,
    unmoved: bool,
    reads: Vec<(Option<PathId>, String)>,
    trees: Vec<Option<PathId>>,
}

impl Listings {
    /// The folders `now` lists more, if it has all of these and unchanged.
    pub(super) fn added(&self, now: &Self) -> Option<Vec<Option<PathId>>> {
        let old: HashMap<_, _> = self.reads.iter().map(|(dir, hash)| (dir, hash)).collect();
        let new: HashMap<_, _> = now.reads.iter().map(|(dir, hash)| (dir, hash)).collect();
        old.iter()
            .all(|(dir, hash)| new.get(dir) == Some(hash))
            .then(|| {
                let more = new.keys().filter(|dir| !old.contains_key(*dir));
                more.map(|dir| **dir).collect()
            })
    }

    /// The later listings, in the state of the launch: proved the same.
    pub(super) fn grow(&mut self, now: &Self) {
        self.reads.clone_from(&now.reads);
        self.trees.clone_from(&now.trees);
    }

    fn of(epoch: u64, key: &FileKey) -> Self {
        Self {
            epoch,
            unmoved: false,
            reads: key.listings.clone(),
            trees: key.trees.clone(),
        }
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

pub struct Selection {
    pub(super) file: TestFileRef,
    pub(super) key: String,
    pub(super) inputs: Vec<PathId>,
    pub(super) remote: Option<String>,
    pub(super) listings: Listings,
    /// Reported paths the run made itself, and has removed: never an input.
    pub(super) scratch: HashSet<String>,
    /// Those of which something is left, with what is left.
    pub(super) left: HashMap<String, PathBuf>,
    pub(super) frame: Option<Frame>,
}

impl Selection {
    /// Look now, not earlier: a run can leave what it made behind.
    pub(super) fn settle_scratch(&mut self, root: &Path) {
        let paths = std::mem::take(&mut self.left);
        for (path, top) in paths {
            if crate::listing::gone(root, &top) {
                self.scratch.insert(path);
            } else {
                self.left.insert(path, top);
            }
        }
    }

    /// All regular and absent file inputs of the key, including the test.
    pub fn new(file: TestFileRef, key: impl Into<String>, inputs: Vec<PathId>) -> Self {
        Self {
            file,
            key: key.into(),
            inputs,
            remote: None,
            listings: Listings::default(),
            scratch: HashSet::new(),
            left: HashMap::new(),
            frame: None,
        }
    }

    pub(crate) fn framed(mut self, frame: Option<Frame>) -> Self {
        self.frame = frame;
        self
    }

    pub(crate) fn with_listings(mut self, epoch: u64, key: &FileKey) -> Self {
        self.listings = Listings::of(epoch, key);
        self
    }

    pub fn on_remote(mut self, machine: impl Into<String>) -> Self {
        self.remote = Some(machine.into());
        self
    }
}

/// The independently revalidated key. None at the call site means no proof.
pub struct Current {
    pub(super) key: String,
    pub(super) remote: Option<String>,
    pub(super) listings: Listings,
    pub(super) frame: Option<Frame>,
    pub(super) inputs: Vec<PathId>,
}

impl Current {
    pub fn local(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            remote: None,
            listings: Listings::default(),
            frame: None,
            inputs: vec![],
        }
    }

    pub(crate) fn framed(mut self, frame: Option<Frame>, inputs: &[PathId]) -> Self {
        self.frame = frame;
        self.inputs = inputs.to_vec();
        self
    }

    pub(crate) fn with_listings(mut self, epoch: u64, key: &FileKey) -> Self {
        self.listings = Listings::of(epoch, key);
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
        Self::local(key).on_remote(machine)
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
