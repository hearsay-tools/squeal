use super::{Directory, Id, directory, invalid, path};
use crate::{
    listing::Pass,
    outcomes::{Current, Selection},
    paths::PathId,
    revision::{Ledger, Staged},
};
use squeal_json::JsString;
use squeal_keys::{environment::EnvironmentRecord, js::compare_utf16};
use squeal_store::repos::TestFileRef;
use squeal_wire::runner::{Change, InvalidatedPath};
use std::{
    collections::{BTreeSet, HashMap},
    io,
    sync::Weak,
};

#[derive(Debug)]
pub struct Imports {
    pub path: PathId,
    pub static_paths: Vec<PathId>,
    pub dynamic: Vec<PathId>,
}

pub struct ProjectKey {
    pub environment: EnvironmentRecord,
    pub(super) walk_files: Option<Box<[ClosurePath]>>,
    pub installed: String,
    pub note: Option<JsString>,
    pub patches: String,
    // Physical patch directories and link dependencies, never hash inputs.
    pub(super) patch_components: BTreeSet<PathId>,
    pub(super) patch_subtrees: BTreeSet<PathId>,
    pub(super) patch_inodes: BTreeSet<u64>,
    pub(super) patch_unbounded: bool,
    pub roots: Option<Vec<PathId>>,
    pub imports: Option<Vec<Imports>>,
}

#[derive(Debug)]
pub(super) enum ClosurePath {
    File(PathId),
    Listing(Directory),
    Git,
}

#[derive(Debug)]
pub struct FileKey {
    pub(super) closure: Box<[ClosurePath]>,
    pub key: String,
    pub dependencies: String,
    pub runtime: String,
    pub inputs: Vec<PathId>,
    pub listings: Vec<(Option<PathId>, String)>,
    pub imports: Option<Vec<Imports>>,
    pub view: Option<String>,
    pub unmade: Vec<PathId>,
    pub(crate) declared: Vec<PathId>,
    pub(crate) created: Vec<PathId>,
    pub(crate) excluded: Vec<PathId>,
}

impl FileKey {
    /// Resolve exactly the ordered key segments used for the walk view, before inventory ack.
    pub fn closure_paths(&self, ledger: &Ledger) -> io::Result<Vec<String>> {
        if self.closure.is_empty() {
            return Err(invalid("inventory already acknowledged"));
        }
        resolve(ledger, &self.closure)
    }
}

impl ProjectKey {
    /// Resolve environment_walks.files before inventory ack, not the sorted D3 descriptor.
    pub fn walk_files(&self, ledger: &Ledger) -> io::Result<Vec<String>> {
        let files = self
            .walk_files
            .as_deref()
            .ok_or_else(|| invalid("inventory already acknowledged"))?;
        resolve(ledger, files)
    }
}

fn resolve(ledger: &Ledger, paths: &[ClosurePath]) -> io::Result<Vec<String>> {
    paths
        .iter()
        .map(|p| match *p {
            ClosurePath::File(id) => Ok(path(ledger, id)?.to_owned()),
            ClosurePath::Listing(dir) => super::marker(ledger, dir),
            ClosurePath::Git => Ok(".git".into()),
        })
        .collect()
}

pub struct Impact {
    pub affected: Vec<TestFileRef>,
    /// Even a same-names replacement is a barrier for running readers.
    pub listing_readers: Vec<TestFileRef>,
    pub invalidations: Vec<InvalidatedPath>,
}

// All three sources of movement describe the same physical namespace.
// A moved listing names the directory itself, not the child that changed.
#[derive(Default)]
struct PatchDelta {
    root_moved: bool,
    inodes: BTreeSet<u64>,
    exact: BTreeSet<PathId>,
    prefixes: BTreeSet<PathId>,
}

impl PatchDelta {
    fn files(ledger: &Ledger, rev: &Staged, match_aliases: bool) -> io::Result<Self> {
        let mut delta = Self::default();
        for id in rev
            .changes()
            .iter()
            .map(|c| c.path)
            .chain(rev.touched().iter().copied())
        {
            delta.observe(ledger, Some(id))?;
        }
        // Every change or touch has an update. Exclude seeds and racy rereads.
        // A link can be introduced or retired, so either side is evidence.
        if match_aliases && !delta.exact.is_empty() {
            for update in rev
                .updates()
                .iter()
                .filter(|u| delta.exact.contains(&u.path))
            {
                for record in [ledger.record(update.path), update.record.as_ref()]
                    .into_iter()
                    .flatten()
                {
                    delta.inodes.insert(record.stat.inode);
                }
            }
        }
        Ok(delta)
    }

    fn observe(&mut self, ledger: &Ledger, id: Directory) -> io::Result<()> {
        let Some(id) = id else {
            self.root_moved = true;
            return Ok(());
        };
        if self.exact.insert(id) {
            self.prefixes.insert(id);
            let mut name = path(ledger, id)?;
            while let Some((parent, _)) = name.rsplit_once('/') {
                if let Some(prefix) = ledger.paths().lookup(parent.as_bytes()) {
                    self.prefixes.insert(prefix);
                }
                name = parent;
            }
        }
        Ok(())
    }

    fn affects(&self, key: &ProjectKey) -> bool {
        // Every named ancestor was recorded by the rooted walk. Root has
        // no path id. An interrupted walk cannot rule out any actual delta.
        if key.patch_unbounded {
            return self.root_moved || !self.exact.is_empty();
        }
        (self.root_moved && !key.patch_subtrees.is_empty())
            // Ledger stats lack device ids. Equal inode numbers may alias;
            // a missing inode cannot rule out any patch file.
            || (!key.patch_inodes.is_empty()
                && (self.inodes.contains(&0) || !key.patch_inodes.is_disjoint(&self.inodes)))
            || !key.patch_components.is_disjoint(&self.exact)
            || !key.patch_subtrees.is_disjoint(&self.prefixes)
    }
}

/// Reverse edges store only a checked file slot and an interned path.
pub struct Index {
    pub projects: HashMap<String, ProjectKey>,
    live: Weak<()>,
    epoch: u64,
    files: Vec<(Id, FileKey)>,
    slots: HashMap<Id, u32>,
    readers: HashMap<PathId, Vec<u32>>,
    directories: HashMap<Directory, Vec<u32>>,
    pub(super) declared: Vec<super::policy::Rule>,
}

impl Index {
    pub(crate) fn release_closures(&mut self) {
        for project in self.projects.values_mut() {
            project.walk_files = None;
        }
        for (_, key) in &mut self.files {
            key.closure = Box::default();
        }
    }

    pub(super) fn new(live: Weak<()>, epoch: u64, declared: Vec<super::policy::Rule>) -> Self {
        Self {
            live,
            epoch,
            declared,
            projects: HashMap::new(),
            files: vec![],
            slots: HashMap::new(),
            readers: HashMap::new(),
            directories: HashMap::new(),
        }
    }
    pub(super) fn add(&mut self, id: Id, entry: FileKey) -> io::Result<()> {
        let slot = u32::try_from(self.files.len()).map_err(io::Error::other)?;
        if self.slots.insert(id.clone(), slot).is_some() {
            return Err(invalid("duplicate test closure"));
        }
        for &input in &entry.inputs {
            self.readers.entry(input).or_default().push(slot);
        }
        for (dir, _) in &entry.listings {
            self.directories.entry(*dir).or_default().push(slot);
        }
        self.files.push((id, entry));
        Ok(())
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
            Selection::new(file.clone(), &key.key, key.inputs.clone())
                .with_listings(self.epoch, &key.listings)
        })
    }
    pub(crate) fn rows(&self) -> &[(Id, FileKey)] {
        &self.files
    }
    // Status needs the same proof predicate, but not a copy of the listing evidence.
    pub(crate) fn is_current(&self, ledger: &Ledger, key: &FileKey) -> bool {
        self.fresh(ledger) && key.unmade.is_empty()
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
        (self.live.upgrade().is_some() && ledger.epoch() == self.epoch).then(|| {
            Current::verified_remote(&key.key, machine).with_listings(self.epoch, &key.listings)
        })
    }
    /// Only call on a newly revalidated index with no intervening listing barrier.
    pub fn current(&self, ledger: &Ledger, file: &TestFileRef) -> Option<Current> {
        let key = self.get(ledger, file)?;
        self.is_current(ledger, key)
            .then(|| Current::local(&key.key).with_listings(self.epoch, &key.listings))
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
        let changes = rev.changes().iter().map(|c| {
            (
                c.path,
                if c.old_hash.is_none() {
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
            if let Some(readers) = self.readers.get(&id) {
                affected.extend(readers);
            }
            if name == "squeal.config.json"
                || name.ends_with(".gitignore")
                || name.split('/').any(|p| p == "node_modules")
            {
                affected.extend(self.slots.values());
            } else if matches!(kind, Change::Add | Change::Delete) {
                for rule in &self.declared {
                    if rule.matches(name) {
                        for ((_, test), slot) in &self.slots {
                            if rule.applies(path(ledger, *test)?) {
                                affected.insert(*slot);
                            }
                        }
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
            affected: self.refs(ledger, affected)?,
            listing_readers: self.refs(ledger, listed)?,
            invalidations,
        })
    }
}
