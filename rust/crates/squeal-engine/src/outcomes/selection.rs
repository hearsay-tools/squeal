use super::{Ledger, PathId, TestFileRef, Value, doubt::Doubt};
use crate::{
    keying::{Commit, Config, FileKey, Head, NO_HEAD},
    listing::{Git, Own, Stamp, Unmoved},
    revision::Content,
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::Arc,
};

type ListingRead = (Option<PathId>, String);

/// Supplied only by the key index, never by a runner report. None names root.
#[derive(Clone, Default)]
pub(super) struct Listings {
    epoch: u64,
    unmoved: bool,
    reads: Vec<ListingRead>,
    trees: Vec<Option<PathId>>,
    linked: Vec<Option<PathId>>,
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
            linked: key.linked.clone(),
            top: Stamp::default(),
            topped: key.top.is_some(),
        }
    }

    pub(super) fn folders(&self) -> impl Iterator<Item = Option<PathId>> + '_ {
        self.reads.iter().map(|(dir, _)| *dir)
    }

    pub(super) fn without(&self, names: &HashSet<PathId>) -> Self {
        let other = |dir: &Option<PathId>| dir.is_none_or(|dir| !names.contains(&dir));
        let mut rest = self.clone();
        rest.reads.retain(|(dir, _)| other(dir));
        rest.trees.retain(other);
        rest.linked.retain(other);
        rest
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

    pub(super) fn moved_to<'a>(&'a self, now: &'a Self) -> impl Iterator<Item = Option<PathId>> {
        self.moved(&now.reads)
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
    /// listed at both ends, and all of them the same (032-530). The key of the
    /// start need not say that it was a recursive read: an import and what the
    /// stable release stored name the folders one by one (032-1309). Nothing can
    /// have been in one of them that the names at the end do not have, except
    /// through a link. Two things no look here sees, with or without the root at
    /// the start: a mount over a folder that is gone again before the end, and
    /// names that exist only on a test machine (032-1107).
    pub(super) fn covers_tree(&self, now: &Self, ledger: &Ledger, start: u64, dir: &str) -> bool {
        self.covers(now, ledger, start, dir) && self.reads == now.reads && {
            let dir = ledger.paths().lookup(dir.as_bytes());
            now.trees.contains(&dir) && (self.trees.contains(&dir) || !now.linked.contains(&dir))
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

/// The inputs and listings of a selection, to put back.
pub(super) type Before = (Arc<[PathId]>, Listings);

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

/// What the repository said where the run took place, each time that it looked.
fn said<'a>(row: &'a Value, field: &str) -> impl Iterator<Item = &'a str> + use<'a> {
    let said = row["gitLook"][field].as_array();
    said.into_iter().flatten().filter_map(Value::as_str)
}

pub struct Selection {
    pub(super) file: TestFileRef,
    pub(crate) allow_empty: bool,
    pub(super) key: String,
    pub(super) inputs: Arc<[PathId]>,
    facts: Facts,
    pub(super) runtime: Runtime,
    pub(super) remote: Option<String>,
    /// It can keep no result, and its own file need not be in the ledger.
    pub(super) outside: bool,
    /// The files outside the worktree that the key of its project has, there
    /// or not (032-1360).
    pub(super) beside: Vec<String>,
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
    pub(super) doubt: Doubt,
    /// The key names the worktree's `.git`.
    git: bool,
    /// What the repository says, if the key has that too.
    head: Option<Arc<Head>>,
    /// See `FileKey::there`.
    there: Option<Arc<str>>,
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

    /// The run looked into `.git`, at nothing that the key has not, and all of it
    /// said the same all the time as the key does (032-1021).
    pub(super) fn saw_head(&self, row: &Value) -> bool {
        // It is no result of this key, whatever it saw.
        if self.runs_there_only() {
            return true;
        }
        let (Some(git), Some(own)) = (&self.unmoved.git, &self.head) else {
            return false;
        };
        let [head, config, commit] = git.still();
        let there = matches!(git, Git::There);
        let all = |field, still: bool, own: &dyn Fn(&str) -> bool| {
            let mut said = said(row, field).peekable();
            still && said.peek().is_some() && said.all(own)
        };
        let has = |field| row["gitLook"].get(field).is_some();
        !has("unheld")
            && all("heads", head, &|said| *said == *own.text)
            && (!has("configs")
                || own.config.as_ref().is_some_and(|own| {
                    let own = match own {
                        _ if there => self.there.as_deref(),
                        Config::Own { here, .. } => here.as_deref(),
                        Config::Machine => None,
                    };
                    all("configs", config, &|said| own == Some(said))
                }))
            && (!has("commits")
                || own.commit.as_ref().is_some_and(|own| {
                    // Here a packed ref has no file, and the key says so.
                    let packed = |said: &str| !there && !own.loose && said == NO_HEAD;
                    all("commits", commit, &|said| said == own.id || packed(said))
                }))
    }

    /// The key has the settings of a machine, but this run was here. A session is
    /// told what it said, and none of it is kept (`Decision::Seen`), also not where
    /// both have the same settings now (032-1263).
    pub(super) fn runs_there_only(&self) -> bool {
        let machine = |head: &Arc<Head>| head.config == Some(Config::Machine);
        self.remote.is_none() && self.head.as_ref().is_some_and(machine)
    }

    /// Why that is not so, though the key has it, and at which looks.
    pub(super) fn other_head<'a>(&self, row: &'a Value) -> Option<(&'static str, Vec<&'a str>)> {
        let looks = |field| said(row, field).collect();
        if row["gitLook"].get("unheld").is_some() {
            return Some(("looked at names in .git that no key holds", looks("unheld")));
        }
        let own = self.head.as_deref()?;
        let git = &row["gitLook"];
        let new = git.get("configs").is_some() && own.config.is_none()
            || git.get("commits").is_some() && own.commit.is_none();
        if git.is_null() || new || self.saw_head(row) {
            return None;
        }
        let heads: Vec<_> = said(row, "heads").collect();
        let branch = |head: &str| head.starts_with("ref:");
        let one = |field| said(row, field).count() < 2;
        let why = match heads[..] {
            [there] if there != &*own.text && self.remote.is_some() => {
                if there == NO_HEAD {
                    "looked into .git, and the test machine has no repository there"
                } else if branch(there) || branch(&own.text) {
                    "looked into .git, and the test machine has another branch checked out"
                } else {
                    "looked into .git, and the test machine has another commit checked out"
                }
            }
            [there] if there == &*own.text && self.remote.is_some() && one("configs") => {
                let commit = |own: &Commit| said(row, "commits").all(|said| said == own.id);
                if own.commit.as_ref().is_some_and(|own| !commit(own)) {
                    "looked into .git, and the test machine has another commit checked out"
                } else {
                    "looked into .git, and the repository on the test machine has settings of its own"
                }
            }
            _ => "looked into .git while HEAD or the settings there moved",
        };
        Some((why, looks("looks")))
    }

    /// What `now` holds beyond this selection, if the two keys can differ only
    /// in the files and folders they name. That can be nothing: a file of the
    /// project is an input of each test, and a test that reads it names it too.
    pub(super) fn grown<'a>(&'a self, now: &'a Current) -> Option<Grown<'a>> {
        let same = self.facts.is_some()
            && self.facts == now.facts
            && (!now.listings.topped || self.listings.same_top(&now.listings));
        let folders = self.listings.added(&now.listings)?;
        // A guest can gain a flat listing, never a new recursive walk, also not
        // one of folders that the key held already (032-1220).
        if now.remote.is_some() && self.listings.trees != now.listings.trees {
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
    pub(super) fn grow(&mut self, now: &Current) -> Before {
        // A link below a new recursive walk can have led to another directory at
        // launch. Node lists its names too, and no listing says so (032-1220).
        let mut trees = now.listings.trees.clone();
        trees.retain(|dir| self.listings.trees.contains(dir) || !now.listings.linked.contains(dir));
        let listings = Listings {
            epoch: self.listings.epoch,
            unmoved: self.listings.unmoved,
            reads: now.listings.reads.clone(),
            trees,
            linked: now.listings.linked.clone(),
            top: self.listings.top.clone(),
            topped: now.listings.topped,
        };
        (
            std::mem::replace(&mut self.inputs, now.inputs.clone()),
            std::mem::replace(&mut self.listings, listings),
        )
    }

    /// All regular and absent file inputs of the key, including the test.
    pub fn new(
        file: TestFileRef,
        key: impl Into<String>,
        inputs: impl Into<Arc<[PathId]>>,
    ) -> Self {
        Self {
            file,
            allow_empty: true,
            key: key.into(),
            inputs: inputs.into(),
            facts: None,
            runtime: Runtime::default(),
            remote: None,
            outside: false,
            beside: vec![],
            listings: Listings::default(),
            scratch: HashSet::new(),
            folders: HashSet::new(),
            left: HashMap::new(),
            unmoved: Unmoved::default(),
            never: HashSet::new(),
            doubt: Doubt::default(),
            git: false,
            head: None,
            there: None,
        }
    }

    pub(crate) fn with_key(mut self, epoch: u64, environment: &str, key: &FileKey) -> Self {
        self.listings = Listings::of(epoch, key);
        self.git = key.git;
        self.head.clone_from(&key.head);
        self.there.clone_from(&key.there);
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

    pub(crate) fn with_beside(mut self, names: impl Iterator<Item = String>) -> Self {
        self.beside = names.collect();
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
    pub(super) inputs: Arc<[PathId]>,
    facts: Facts,
    pub(super) runtime: Runtime,
    pub(super) remote: Option<String>,
    /// It keeps no result.
    pub(super) outside: bool,
    /// Which of its inputs are held as absent though they can exist, as a name
    /// behind a link: a look at the disk that finds one is no move of it.
    pub(super) beyond: Vec<PathId>,
    pub(super) listings: Listings,
    /// It moved during the run, by what the run can have written itself: no
    /// result of the run counts, but its failure is told (032-1318).
    pub(crate) by_run: bool,
}

impl Current {
    pub fn local(key: impl Into<String>) -> Self {
        Self {
            loaded: vec![],
            unmade: vec![],
            guest: false,
            key: key.into(),
            inputs: Arc::default(),
            facts: None,
            runtime: Runtime::default(),
            remote: None,
            outside: false,
            beyond: vec![],
            listings: Listings::default(),
            by_run: false,
        }
    }

    /// The same with only these inputs and listings.
    pub(super) fn without(&self, inputs: Arc<[PathId]>, listings: Listings) -> Self {
        Self {
            loaded: self.loaded.clone(),
            unmade: self.unmade.clone(),
            guest: self.guest,
            key: self.key.clone(),
            inputs,
            facts: self.facts.clone(),
            runtime: Runtime {
                excluded: self.runtime.excluded.clone(),
                created: self.runtime.created.clone(),
            },
            remote: self.remote.clone(),
            outside: self.outside,
            beyond: self.beyond.clone(),
            listings,
            by_run: self.by_run,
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
