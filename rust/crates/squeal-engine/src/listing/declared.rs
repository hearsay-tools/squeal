//! What is in the ignored folders that a glob of `inputs` names (032-717). Git
//! tells of such a folder, but not of its files. Which of them are inputs, the
//! key step decides, as for the names that git lists.
use super::{
    Listing, Pass,
    inspect::{Entry, Root},
    leads::real,
    path,
    views::look,
};
use crate::{paths::PathId, revision::Ledger};
use rustix::fs::FileType;
use squeal_policy::InputReach;
use squeal_watch::Batch as Hints;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::PathBuf,
    sync::Arc,
};

/// So many names of one ignored folder are read, and no more: each pass that a
/// change there asks for reads them again.
const LIMIT: usize = 50_000;

#[derive(Default, PartialEq, Eq)]
pub(super) struct Folder {
    files: BTreeSet<String>,
    dirs: BTreeSet<PathId>,
    /// Why `files` is not all.
    unread: Option<String>,
}
/// By the path that git ignores. None until a pass has looked.
pub(super) type Found = Option<BTreeMap<String, Arc<Folder>>>;

#[derive(Default)]
pub(super) struct Declared {
    rules: Arc<Vec<InputReach>>,
    pub found: Found,
}

impl Listing {
    /// Register the globs of `inputs`, for each rule. True until a pass has looked.
    pub(crate) fn declare(&mut self, rules: &Arc<Vec<InputReach>>) -> bool {
        let none = self.declared.rules.is_empty() && rules.is_empty();
        if !none && !Arc::ptr_eq(&self.declared.rules, rules) {
            self.declared = Declared {
                rules: rules.clone(),
                found: rules.is_empty().then(BTreeMap::new),
            };
            self.registration = Arc::new(());
        }
        !none && self.declared.found.is_none()
    }
    fn found(&self) -> impl Iterator<Item = (&String, &Arc<Folder>)> {
        self.declared.found.iter().flatten()
    }
    pub(crate) fn ignored(&self) -> impl Iterator<Item = &str> {
        self.found()
            .flat_map(|(_, f)| f.files.iter().map(String::as_str))
    }
    pub(crate) fn ignores(&self, path: &str) -> bool {
        self.found().any(|(_, f)| f.files.contains(path))
    }
    /// The ignored folders that were not read whole, and why.
    pub(crate) fn unread(&self) -> impl Iterator<Item = (&str, &str)> {
        self.found()
            .filter_map(|(name, f)| Some((name.as_str(), f.unread.as_deref()?)))
    }

    pub(super) fn observe_declared(
        &self,
        root: &Root,
        ledger: &mut Ledger,
        excluded: &BTreeSet<PathBuf>,
        hints: &Hints,
        full: bool,
    ) -> io::Result<Found> {
        let mut found = BTreeMap::new();
        for ignored in excluded {
            // No glob can name another one.
            let Some(name) = ignored.to_str() else {
                continue;
            };
            if !self.declared.rules.iter().any(|r| r.names(name)) {
                continue;
            }
            // `Pass::moved` names it, also when it is a file or gone.
            ledger.intern(name.as_bytes())?;
            let near = |p: &PathBuf| p.starts_with(ignored) || ignored.starts_with(p);
            let old = self.declared.found.as_ref().and_then(|f| f.get(name));
            let folder = match old {
                Some(old) if !full && old.unread.is_none() && !hints.paths.iter().any(near) => {
                    old.clone()
                }
                _ => Arc::new(self.read_ignored(root, ledger, name)?),
            };
            found.insert(name.to_owned(), folder);
        }
        Ok(Some(found))
    }

    fn read_ignored(&self, root: &Root, ledger: &mut Ledger, top: &str) -> io::Result<Folder> {
        let mut folder = Folder::default();
        match root.inspect_nested(path(top.as_bytes()))? {
            Entry::File(..) => {
                folder.files.insert(top.to_owned());
                return Ok(folder);
            }
            Entry::Missing | Entry::Other => return Ok(folder),
            _ => (),
        }
        let mut queue = vec![top.to_owned()];
        let mut seen = 0;
        while let Some(dir) = queue.pop() {
            let (read, entries) = look(root, &dir)?;
            if !read.listed() {
                folder.unread = Some(format!("the folder {dir} cannot be listed"));
                continue;
            }
            folder.dirs.insert(ledger.intern(dir.as_bytes())?);
            seen += entries.len();
            if seen > LIMIT {
                folder.unread = Some(format!("{top} holds more than {LIMIT} files"));
                break;
            }
            for (name, kind) in entries {
                // `look` lists no folder with another name.
                let name = str::from_utf8(&name).map_err(io::Error::other)?;
                let path = format!("{dir}/{name}");
                if kind == FileType::Symlink && self.leaves(&path) {
                    folder.unread = Some(format!("the link {path} leads outside the project"));
                }
                match kind {
                    FileType::RegularFile | FileType::Symlink => {
                        folder.files.insert(path);
                    }
                    FileType::Directory
                        if name != ".git" && self.declared.rules.iter().any(|r| r.opens(&path)) =>
                    {
                        queue.push(path);
                    }
                    _ => (),
                }
            }
        }
        Ok(folder)
    }

    /// Nothing tells of an edit behind such a link. One that no glob takes, or
    /// goes through, is no matter.
    fn leaves(&self, link: &str) -> bool {
        let rules = &self.declared.rules;
        let target = real(&self.repo.root.join(link));
        target.zip(real(&self.repo.root)).is_some_and(|(to, root)| {
            let through = to.is_dir();
            !to.starts_with(root)
                && rules
                    .iter()
                    .any(|r| r.takes(link) || through && r.opens(link))
        })
    }

    /// The ignored folders in which another file is there than before.
    pub(super) fn redeclared(&self, now: &Found) -> Vec<String> {
        let (Some(old), Some(now)) = (&self.declared.found, now) else {
            return vec![];
        };
        let names: BTreeSet<_> = old.keys().chain(now.keys()).collect();
        let moved = names
            .into_iter()
            .filter(|&name| old.get(name) != now.get(name));
        moved.cloned().collect()
    }
    /// The folders in reach of a rule that this user may open now and could not
    /// before, or the other way round.
    pub(super) fn reopened(
        &self,
        ledger: &mut Ledger,
        shut: &[Vec<u8>],
    ) -> io::Result<Vec<String>> {
        let old = &self.rules.shut;
        let gone = old.iter().filter(|dir| !shut.contains(dir));
        let moved = gone.chain(shut.iter().filter(|dir| !old.contains(dir)));
        let mut names = vec![];
        for dir in moved.filter_map(|dir| str::from_utf8(dir).ok()) {
            let name = dir.trim_end_matches('/');
            if self.declared.rules.iter().any(|r| r.opens(name)) {
                // `Pass::moved` names it.
                ledger.intern(name.as_bytes())?;
                names.push(dir.to_owned());
            }
        }
        Ok(names)
    }
}

/// The folders to watch: a new name there is news.
pub(super) fn folders(found: &Found) -> impl Iterator<Item = PathId> {
    let folders = found.iter().flatten();
    folders.flat_map(|(_, f)| f.dirs.iter().copied())
}

impl Pass {
    /// See `Listing::redeclared` and `Listing::reopened`.
    pub(crate) fn redeclared(&self) -> &[String] {
        &self.redeclared
    }
}
