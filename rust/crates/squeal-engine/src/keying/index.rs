use super::{Directory, Id, Imports, directory, ids::IdMap, invalid, path};
use crate::{
    listing::{Listing, Pass},
    outcomes::{Current, Selection},
    paths::PathId,
    revision::{Ledger, Staged, hash_outside},
};
use squeal_json::JsString;
use squeal_keys::{
    environment::EnvironmentRecord,
    files::{GIT_COMMIT_PATH, GIT_CONFIG_PATH, GIT_ENTRY_PATH, GIT_HEAD_PATH},
    js::compare_utf16,
};
use squeal_store::repos::TestFileRef;
use squeal_wire::runner::{Change, InvalidatedPath};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    io,
    sync::{Arc, OnceLock, Weak},
};

/// An import graph as the store keeps it.
pub struct Packed {
    pub hash: String,
    pub bytes: Vec<u8>,
}
/// Made once for a graph, however often its file is keyed (032-548).
#[derive(Clone, Default)]
pub struct Pack(Arc<OnceLock<Arc<Packed>>>);
impl Pack {
    pub fn get<T: Into<Arc<Packed>>>(
        &self,
        make: impl FnOnce() -> io::Result<T>,
    ) -> io::Result<Arc<Packed>> {
        if let Some(packed) = self.0.get() {
            return Ok(packed.clone());
        }
        let packed = make()?.into();
        Ok(self.0.get_or_init(|| packed).clone())
    }
}
/// It says nothing that the graph does not.
impl PartialEq for Pack {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}
impl Eq for Pack {}
impl std::fmt::Debug for Pack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pack")
    }
}

pub struct ProjectKey {
    pub(super) replay: Option<super::reads::InstallReplay>,
    pub environment: EnvironmentRecord,
    /// `Environment::filters_from`, never a hash input.
    pub filters_from: Option<String>,
    /// Which side runs each test, and the Git settings of the other one.
    pub elsewhere: Option<squeal_wire::runner::Places>,
    /// Vitest resolves computed imports from `root`, not its test `dir` (032-1099).
    pub(crate) vitest_root: Option<String>,
    pub(super) walk_files: Option<Box<[ClosurePath]>>,
    pub(crate) installed_inputs: Vec<String>,
    /// `Environment::observed_loads`.
    pub(super) observed_loads: bool,
    /// `Environment::optional_files`. The runner reads them once, as it starts.
    pub(crate) optional: Box<[PathId]>,
    pub installed: String,
    /// `Project::outside`, with what the key has of each file.
    pub(crate) outside: Vec<(String, Option<String>)>,
    /// The folders outside the worktree that `installed` follows (032-613).
    pub(crate) folders: crate::install::Folders,
    pub note: Option<JsString>,
    pub patches: String,
    // Physical patch directories and link dependencies, never hash inputs.
    pub(super) patch_components: BTreeSet<PathId>,
    pub(super) patch_subtrees: BTreeSet<PathId>,
    pub(super) patch_inodes: BTreeSet<u64>,
    pub(super) patch_unbounded: bool,
    pub roots: Option<Vec<PathId>>,
    pub imports: Option<Vec<Arc<Imports>>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum ClosurePath {
    File(PathId),
    Listing(Directory),
    /// The worktree itself, as a test lists it.
    Top,
    Git,
    /// What `HEAD` says, for a test that looks into `.git`.
    Head,
    /// The repository's settings, for one that reads them there.
    Config,
    /// The commit of the branch, for one that reads the branch's ref file.
    Commit,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileKey {
    pub(super) closure: Arc<[ClosurePath]>,
    pub key: String,
    pub dependencies: String,
    pub runtime: String,
    /// The segments that stand for neither a file nor one of `listings`.
    pub(crate) loose: String,
    /// One list for the kept key, the index and each run (032-1247).
    pub inputs: Arc<[PathId]>,
    pub listings: Vec<(Option<PathId>, String)>,
    /// Those that nobody can list, or that are hidden (`listing/restless.rs`).
    pub(crate) unlisted: Vec<Option<PathId>>,
    /// The names in the worktree itself, if a run of the test listed it.
    pub top: Option<Arc<str>>,
    /// Then the key without them.
    pub(crate) bare: Option<String>,
    /// Recursive roots with every directory they reach in `listings`.
    pub(crate) trees: Vec<Option<PathId>>,
    /// Those of them with a link below.
    pub(crate) linked: Vec<Option<PathId>>,
    /// Why it can keep no result, though its walk is whole (032-767).
    pub outside: Option<String>,
    pub imports: Option<Arc<[Arc<Imports>]>>,
    pub pack: Pack,
    pub view: Option<String>,
    pub(crate) unproven_globs: bool,
    /// It says what kind of entry the worktree's `.git` is. No path id stands
    /// for that one.
    pub(crate) git: bool,
    /// What it has of the repository, if `HEAD` is an input (032-1021). Nor for
    /// this one.
    pub(crate) head: Option<Arc<Head>>,
    /// The Git settings that a run of it on a machine must have found.
    pub(crate) there: Option<Arc<str>>,
    pub unmade: Vec<PathId>,
    pub(crate) declared: Vec<PathId>,
    pub created: Vec<PathId>,
    pub excluded: Vec<PathId>,
}

/// The ordered list of a key, for a reader that names its paths later.
#[derive(Clone, Eq, PartialEq)]
pub struct ClosureList(Arc<[ClosurePath]>);
impl ClosureList {
    /// A dense number for each entry. Within one ledger, it has one name.
    pub fn slots(&self) -> impl Iterator<Item = usize> {
        self.0.iter().map(|p| match *p {
            ClosurePath::Git => 0,
            ClosurePath::Listing(None) | ClosurePath::Top => 1,
            ClosurePath::Head => 2,
            ClosurePath::Config => 3,
            ClosurePath::Commit => 4,
            ClosurePath::File(id) => 5 + 2 * id.slot() as usize,
            ClosurePath::Listing(Some(id)) => 6 + 2 * id.slot() as usize,
        })
    }
    /// The name of the entry at this position.
    pub fn name(&self, ledger: &Ledger, at: usize) -> io::Result<String> {
        name(ledger, &self.0[at])
    }
    /// With these files too, in the order that a plan gives them.
    pub fn with(&self, ledger: &Ledger, files: &[PathId]) -> io::Result<Self> {
        let mut paths = self.0.to_vec();
        let mut names = resolve(ledger, &paths)?;
        for &id in files {
            let new = path(ledger, id)?;
            if let Err(at) = names.binary_search_by(|old| compare_utf16(old, new)) {
                names.insert(at, new.into());
                paths.insert(at, ClosurePath::File(id));
            }
        }
        Ok(Self(paths.into()))
    }
}

/// Which paths one key after the other has as inputs.
#[derive(Default)]
pub(crate) struct Lazy {
    /// By path: the last key that has it.
    seen: Vec<u32>,
    key: u32,
}
impl Lazy {
    /// Each target of an `import()` in the walk is an input of the key, so an
    /// edit of one reaches this file. False also without the imports.
    pub fn all_inputs(&mut self, key: &FileKey) -> bool {
        let Some(rows) = &key.imports else {
            return false;
        };
        if rows.iter().all(|r| r.dynamic.is_empty()) {
            return true;
        }
        self.key += 1;
        for id in key.inputs.iter() {
            let slot = id.slot() as usize;
            if self.seen.len() <= slot {
                self.seen.resize(slot + 1, 0);
            }
            self.seen[slot] = self.key;
        }
        let mut targets = rows.iter().flat_map(|r| &r.dynamic);
        targets.all(|id| self.seen.get(id.slot() as usize) == Some(&self.key))
    }
}

impl FileKey {
    /// Before inventory ack, like `closure_paths`.
    pub fn closure(&self) -> io::Result<ClosureList> {
        if self.closure.is_empty() {
            return Err(invalid("inventory already acknowledged"));
        }
        Ok(ClosureList(self.closure.clone()))
    }
    /// Resolve exactly the ordered key segments used for the walk view, before inventory ack.
    pub fn closure_paths(&self, ledger: &Ledger) -> io::Result<Vec<String>> {
        if self.closure.is_empty() {
            return Err(invalid("inventory already acknowledged"));
        }
        resolve(ledger, &self.closure)
    }
}

impl ProjectKey {
    /// The files outside the worktree are as the keys have them. No watch tells
    /// of a change there.
    pub(crate) fn outside_stands(&self, listing: &Listing) -> bool {
        let now = |name: &str| hash_outside(listing.root(), name, listing.format());
        self.outside.iter().all(|(name, hash)| now(name) == *hash)
    }
    /// Resolve environment_walks.files before inventory ack, not the sorted D3 descriptor.
    pub fn walk_files(&self, ledger: &Ledger) -> io::Result<Vec<String>> {
        let files = self
            .walk_files
            .as_deref()
            .ok_or_else(|| invalid("inventory already acknowledged"))?;
        resolve(ledger, files)
    }
    /// The same files, for a reader that names them later.
    pub fn walk_list(&self) -> io::Result<ClosureList> {
        let files = self.walk_files.as_deref();
        let files = files.ok_or_else(|| invalid("inventory already acknowledged"))?;
        Ok(ClosureList(files.into()))
    }
}

fn resolve(ledger: &Ledger, paths: &[ClosurePath]) -> io::Result<Vec<String>> {
    paths.iter().map(|p| name(ledger, p)).collect()
}

fn name(ledger: &Ledger, entry: &ClosurePath) -> io::Result<String> {
    match *entry {
        ClosurePath::File(id) => Ok(path(ledger, id)?.to_owned()),
        ClosurePath::Listing(dir) => super::marker(ledger, dir),
        ClosurePath::Top => super::marker(ledger, None),
        ClosurePath::Git => Ok(GIT_ENTRY_PATH.into()),
        ClosurePath::Head => Ok(GIT_HEAD_PATH.into()),
        ClosurePath::Config => Ok(GIT_CONFIG_PATH.into()),
        ClosurePath::Commit => Ok(GIT_COMMIT_PATH.into()),
    }
}

pub struct Impact {
    pub(crate) patches: bool,
    pub affected: Vec<TestFileRef>,
    /// Even a same-names replacement is a barrier for running readers.
    pub listing_readers: Vec<TestFileRef>,
    pub invalidations: Vec<InvalidatedPath>,
}

mod first;
mod patch;
mod stands;
use patch::PatchDelta;
pub use stands::KeyedGit;
pub(crate) use stands::{Commit, Config, Head, NO_HEAD, Settings, Wants};

/// Reverse edges store only a checked file slot and an interned path.
pub struct Index {
    pub projects: HashMap<String, ProjectKey>,
    pub runtime_notes: Vec<String>,
    pub conflicts: HashMap<TestFileRef, Vec<(String, &'static str)>>,
    pub(crate) shared: HashSet<PathId>,
    live: Weak<()>,
    epoch: u64,
    files: Vec<(Id, FileKey)>,
    slots: HashMap<Id, u32>,
    readers: IdMap<PathId, Vec<u32>>,
    directories: HashMap<Directory, Vec<u32>>,
    /// The files whose key has the names in the worktree itself.
    tops: Vec<u32>,
    pub(super) declared: Vec<super::policy::Rule>,
    pub(crate) unmatched: Vec<String>,
    /// `.git` is a directory. The ledger does not hold it.
    git: Option<bool>,
    head: Head,
    /// The files whose key has what `HEAD` says, and what else these have.
    heads: Vec<u32>,
    wants: Wants,
    /// Inputs that are known to be there, though the ledger has them absent.
    pub(super) beyond: HashSet<PathId>,
}

impl FileKey {
    /// Does its test list this folder?
    pub(crate) fn lists(&self, dir: Option<PathId>) -> bool {
        self.folders().any(|listed| listed == dir)
    }
    /// All that its test lists.
    pub(crate) fn folders(&self) -> impl Iterator<Item = Option<PathId>> {
        let listed = self.listings.iter().map(|(dir, _)| *dir);
        listed.chain(self.unlisted.iter().copied())
    }
}

impl Index {
    pub(crate) fn release_closures(&mut self) {
        for project in self.projects.values_mut() {
            project.walk_files = None;
        }
        for (_, key) in &mut self.files {
            key.closure = Arc::default();
        }
    }

    pub(super) fn new(live: Weak<()>, epoch: u64, declared: Vec<super::policy::Rule>) -> Self {
        Self {
            live,
            epoch,
            declared,
            unmatched: vec![],
            git: None,
            head: Head::default(),
            heads: vec![],
            wants: Wants::default(),
            beyond: HashSet::new(),
            projects: HashMap::new(),
            runtime_notes: vec![],
            conflicts: HashMap::new(),
            shared: HashSet::new(),
            files: vec![],
            slots: HashMap::new(),
            readers: IdMap::default(),
            directories: HashMap::new(),
            tops: vec![],
        }
    }
    /// The folders whose names a key has, and whether one has those in the
    /// worktree itself that git does not ignore.
    pub(crate) fn listed(&self) -> (impl Iterator<Item = Directory> + '_, bool) {
        (self.directories.keys().copied(), !self.tops.is_empty())
    }
    pub(super) fn add(&mut self, id: Id, entry: FileKey) -> io::Result<()> {
        let slot = u32::try_from(self.files.len()).map_err(io::Error::other)?;
        if self.slots.insert(id.clone(), slot).is_some() {
            return Err(invalid("duplicate test closure"));
        }
        for &input in entry.inputs.iter() {
            self.readers.entry(input).or_default().push(slot);
        }
        for (dir, _) in &entry.listings {
            self.directories.entry(*dir).or_default().push(slot);
        }
        if entry.top.is_some() {
            self.tops.push(slot);
        }
        if let Some(head) = &entry.head {
            self.heads.push(slot);
            self.wants = self.wants.and(head.wants());
        }
        self.files.push((id, entry));
        Ok(())
    }
    /// The files whose key has something that is not so `now`.
    pub(crate) fn head_readers(&self, ledger: &Ledger, now: &Head) -> io::Result<Vec<TestFileRef>> {
        let moved = |slot: &u32| {
            let head = self.files[*slot as usize].1.head.as_ref();
            head.is_some_and(|head| **head != now.of(head.wants()))
        };
        self.refs(ledger, self.heads.iter().copied().filter(moved).collect())
    }
    pub(super) fn of(&self, id: &Id) -> Option<&FileKey> {
        Some(&self.files[*self.slots.get(id)? as usize].1)
    }
    /// The keys rest on the absence of these names too (`nowhere.rs`). Only on
    /// a fresh index, right after the ledger took them.
    pub(super) fn hold(&mut self, ledger: &Ledger, found: &super::News) {
        self.epoch = ledger.epoch();
        for (file, names) in found {
            let slot = self.slots[file];
            let key = &mut self.files[slot as usize].1;
            // Others hold the list as it was (032-1247).
            let mut inputs = key.inputs.to_vec();
            for id in names {
                if let Err(at) = inputs.binary_search(id) {
                    inputs.insert(at, *id);
                    self.readers.entry(*id).or_default().push(slot);
                }
            }
            key.inputs = inputs.into();
        }
    }
    /// Snapshot lookup, including old keys for diffing. Not a currentness claim.
    pub fn get(&self, ledger: &Ledger, file: &TestFileRef) -> Option<&FileKey> {
        let id = (
            file.project.clone(),
            ledger.paths().lookup(file.path.as_bytes())?,
        );
        Some(&self.files[*self.slots.get(&id)? as usize].1)
    }
    pub fn selection(&self, ledger: &Ledger, file: &TestFileRef) -> Option<Selection> {
        let key = self.get(ledger, file)?;
        (self.live.upgrade().is_some() && ledger.epoch() == self.epoch).then(|| {
            Selection::new(file.clone(), &key.key, key.inputs.clone()).with_key(
                self.epoch,
                &self.projects[&file.project].environment.hash,
                key,
            )
        })
    }
    /// Test files and the union of their inputs, not one copy per reader.
    pub(crate) fn search_inputs(&self) -> impl Iterator<Item = PathId> + '_ {
        self.readers
            .keys()
            .copied()
            .chain(self.files.iter().map(|((_, id), _)| *id))
    }
    pub(crate) fn rows(&self) -> &[(Id, FileKey)] {
        &self.files
    }
    // Status needs the same proof predicate, but not a copy of the listing evidence.
    pub(crate) fn is_current(&self, ledger: &Ledger, key: &FileKey) -> bool {
        self.fresh(ledger) && key.unmade.is_empty()
    }
    /// Whether a published key rests on the absence of this path.
    pub(crate) fn misses(&self, id: PathId) -> bool {
        self.readers.contains_key(&id) && !self.beyond.contains(&id)
    }
    pub(crate) fn fresh(&self, ledger: &Ledger) -> bool {
        self.live.upgrade().is_some() && ledger.epoch() == self.epoch
    }
    pub(crate) fn remote_current(
        &self,
        ledger: &Ledger,
        file: &TestFileRef,
        machine: &str,
    ) -> Option<Current> {
        let key = self.get(ledger, file)?;
        self.fresh(ledger).then(|| {
            let environment = &self.projects[&file.project].environment.hash;
            Current::verified_remote(&key.key, machine)
                .with_key(self.epoch, environment, key)
                .beyond(|id| self.beyond.contains(id))
        })
    }
    /// Only call on a newly revalidated index with no intervening listing barrier.
    pub fn current(&self, ledger: &Ledger, file: &TestFileRef) -> Option<Current> {
        let key = self.get(ledger, file)?;
        self.is_current(ledger, key).then_some(())?;
        self.finishing(ledger, file)
    }

    /// Only for judging a run. Even a failed proof needs the fresh key to
    /// record why it failed. `Report` checks the outputs before acceptance.
    pub(crate) fn finishing(&self, ledger: &Ledger, file: &TestFileRef) -> Option<Current> {
        let key = self.get(ledger, file)?;
        self.fresh(ledger).then(|| {
            let environment = &self.projects[&file.project].environment.hash;
            Current::local(&key.key)
                .with_key(self.epoch, environment, key)
                .beyond(|id| self.beyond.contains(id))
        })
    }
    /// A runner keeps what it read of this file as it started, and so does its
    /// process: Vitest 4 copies the values of an env file into its variables, and
    /// a configuration that loads them does so once (032-1096).
    pub(crate) fn starts_with(&self, id: PathId) -> bool {
        self.projects.values().any(|p| p.optional.contains(&id))
    }
    /// Is one of these a file that the runner of this project starts with?
    pub(crate) fn starts_project(
        &self,
        ledger: &Ledger,
        project: &str,
        mut paths: impl Iterator<Item = PathId>,
    ) -> bool {
        self.projects.get(project).is_some_and(|p| {
            paths.any(|id| {
                let name = ledger.paths().resolve(id);
                let files = &p.environment.descriptor.files;
                p.optional.contains(&id) || files.iter().any(|f| Some(f.0.as_bytes()) == name)
            })
        })
    }
    /// The files whose published key rests on this path.
    pub(crate) fn readers_of(&self, ledger: &Ledger, id: PathId) -> Vec<TestFileRef> {
        let slots = self.readers.get(&id).into_iter().flatten().copied();
        self.refs(ledger, slots.collect()).unwrap_or_default()
    }
    fn refs(&self, ledger: &Ledger, slots: BTreeSet<u32>) -> io::Result<Vec<TestFileRef>> {
        let mut refs = vec![];
        for slot in slots {
            let (project, id) = &self.files[slot as usize].0;
            refs.push(TestFileRef::new(project, path(ledger, *id)?));
        }
        refs.sort_by(|a, b| {
            compare_utf16(&a.project, &b.project).then_with(|| compare_utf16(&a.path, &b.path))
        });
        Ok(refs)
    }
    fn applies(&self, ledger: &Ledger, rule: &super::policy::Rule) -> io::Result<Vec<u32>> {
        let mut slots = vec![];
        for ((_, test), slot) in &self.slots {
            if rule.applies(path(ledger, *test)?) {
                slots.push(*slot);
            }
        }
        Ok(slots)
    }
    /// Read before accept; act on the returned delta only after ack. On raw
    /// names the JS session cannot be invalidated exactly: discard it.
    pub fn impact(&self, ledger: &Ledger, pass: &Pass) -> io::Result<Impact> {
        let mut affected = BTreeSet::new();
        let mut listed = BTreeSet::new();
        let mut invalidations = vec![];
        let rev = pass.revision();
        let has_patches = self
            .projects
            .values()
            .any(|key| !key.patch_inodes.is_empty());
        let mut delta = PatchDelta::files(ledger, rev, has_patches)?;
        for name in pass.moved() {
            let dir = directory(ledger, name)?;
            let (top, whole) = match dir {
                None => pass.tops(),
                Some(_) => (false, true),
            };
            if top {
                listed.extend(&self.tops);
            }
            if !whole {
                continue;
            }
            delta.observe(ledger, dir)?;
            if let Some(readers) = self.directories.get(&dir) {
                listed.extend(readers);
                invalidations.push(InvalidatedPath {
                    path: name.clone(),
                    kind: Change::Change,
                });
            }
        }
        affected.extend(&listed);
        for dir in pass.redeclared() {
            for rule in self.declared.iter().filter(|r| r.reaches(dir)) {
                affected.extend(self.applies(ledger, rule)?);
            }
        }
        let changes = rev.changes().iter().map(|c| {
            (
                c.path,
                // Another file can be behind every name that goes there: the
                // runner looks its imports up again only for a new name.
                if c.old_hash.is_none() || (c.new_hash.is_some() && pass.relinked(c.path)) {
                    Change::Add
                } else if c.new_hash.is_none() {
                    Change::Delete
                } else {
                    Change::Change
                },
            )
        });
        for (id, kind) in changes.chain(rev.touched().iter().map(|&id| (id, Change::Touch))) {
            let name = path(ledger, id)?;
            let readers = self.readers.get(&id);
            // Git may show a `node_modules`. Only what an install is known by
            // counts there, and that is an input of every file (032-701).
            if readers.is_none() && name.split('/').any(|p| p == "node_modules") {
                continue;
            }
            if let Some(readers) = readers {
                // Ignore only byte changes for this reader. Presence still
                // matters. The writer defers created outputs of active runs
                // to the end check, including a deletion or a change of kind.
                affected.extend(readers.iter().copied().filter(|&slot| {
                    let key = &self.files[slot as usize].1;
                    !key.excluded.contains(&id)
                        || key.created.contains(&id)
                        || matches!(kind, Change::Delete)
                        || (matches!(kind, Change::Add)
                            && ledger.hash(id) == crate::revision::Content::Absent)
                }));
            }
            if name == "squeal.config.json" || name.ends_with(".gitignore") {
                affected.extend(self.slots.values());
            } else if matches!(kind, Change::Add | Change::Delete) {
                for rule in &self.declared {
                    if rule.matches(name) {
                        affected.extend(self.applies(ledger, rule)?);
                    }
                }
            }
            invalidations.push(InvalidatedPath {
                path: name.into(),
                kind,
            });
        }
        let patches: BTreeSet<_> = self
            .projects
            .iter()
            .filter(|(_, key)| delta.affects(key))
            .map(|(project, _)| project)
            .collect();
        if !patches.is_empty() {
            for ((project, _), slot) in &self.slots {
                if patches.contains(project) {
                    affected.insert(*slot);
                }
            }
        }
        Ok(Impact {
            patches: !patches.is_empty(),
            affected: self.refs(ledger, affected)?,
            listing_readers: self.refs(ledger, listed)?,
            invalidations,
        })
    }
}

/// 032-1031: an edit of a target that the key does not have reaches no test.
#[test]
fn a_lazy_import_that_is_no_input_is_seen_for_each_key_alone() {
    let mut ledger = Ledger::default();
    let mut id = |name: &str| ledger.intern(name.as_bytes()).unwrap();
    let [a, page, far] = ["a.js", "page.js", "far/page.js"].map(&mut id);
    let key = |inputs: &[PathId], dynamic: Option<&[PathId]>| FileKey {
        closure: Arc::new([]),
        key: String::new(),
        dependencies: String::new(),
        runtime: String::new(),
        loose: String::new(),
        inputs: inputs.into(),
        listings: vec![],
        unlisted: vec![],
        top: None,
        bare: None,
        trees: vec![],
        linked: vec![],
        outside: None,
        imports: dynamic.map(|targets| {
            let row = |dynamic: Vec<_>| {
                Arc::new(Imports {
                    path: a,
                    static_paths: vec![],
                    dynamic,
                })
            };
            [row(vec![]), row(targets.to_vec())].into()
        }),
        pack: Default::default(),
        view: None,
        unproven_globs: false,
        git: false,
        head: None,
        there: None,
        unmade: vec![],
        declared: vec![],
        created: vec![],
        excluded: vec![],
    };
    let mut lazy = Lazy::default();
    assert!(lazy.all_inputs(&key(&[a, page, far], Some(&[page, far]))));
    // The one before had it.
    assert!(!lazy.all_inputs(&key(&[a, page], Some(&[page, far]))));
    assert!(!lazy.all_inputs(&key(&[], Some(&[page]))));
    assert!(lazy.all_inputs(&key(&[a], Some(&[]))));
    assert!(!lazy.all_inputs(&key(&[a], None)));
}
