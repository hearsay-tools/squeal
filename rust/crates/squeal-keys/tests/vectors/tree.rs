//! The validity harness's writeTree, in memory. All lockfiles in this
//! corpus are written last, so no folder has a later mtime.
use squeal_keys::packages::{EntryKind, InstallSource, ReadLinked};
use std::{cell::RefCell, collections::BTreeMap, io};

#[derive(Default)]
pub struct Tree {
    entries: BTreeMap<String, (EntryKind, Vec<u8>)>,
    pub newer: Option<String>,
    /// The disk outside, by paths from its root. A link with an absolute
    /// target leads there.
    pub outside: Option<Box<Tree>>,
    /// This is that disk.
    pub whole: bool,
    /// The files that were read, each time that they were.
    pub read: RefCell<Vec<String>>,
}

impl Tree {
    // Resolve the test tree's relative links for observations which follow
    // them. Non-following dirent kinds, lstat and readlink stay unchanged.
    fn follow(&self, path: &str) -> io::Result<String> {
        let mut parts = vec![];
        let mut pending = path.split('/').rev().collect::<Vec<_>>();
        let mut followed = 0;
        while let Some(part) = pending.pop() {
            match part {
                "" | "." => continue,
                ".." => {
                    parts.pop().ok_or(io::ErrorKind::PermissionDenied)?;
                    continue;
                }
                _ => parts.push(part),
            }
            if let Some((EntryKind::Link, target)) = self.entries.get(&parts.join("/")) {
                followed += 1;
                if followed > 40 {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                parts.pop();
                let target = std::str::from_utf8(target).unwrap();
                if target.starts_with('/') {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                pending.extend(target.split('/').rev());
            }
        }
        Ok(parts.join("/"))
    }

    pub fn file(&mut self, path: &str, data: impl AsRef<[u8]>) {
        let mut dir = path;
        while let Some((parent, _)) = dir.rsplit_once('/') {
            self.entries
                .insert(parent.to_owned(), (EntryKind::Directory, vec![]));
            dir = parent;
        }
        self.entries
            .insert(path.to_owned(), (EntryKind::File, data.as_ref().to_vec()));
    }

    pub fn link(&mut self, path: &str, target: &str) {
        self.file(path, target);
        self.entries.get_mut(path).unwrap().0 = EntryKind::Link;
    }
}

impl InstallSource for Tree {
    fn read(&self, path: &str) -> io::Result<Option<Vec<u8>>> {
        self.read.borrow_mut().push(path.to_owned());
        Ok(self
            .entries
            .get(&self.follow(path)?)
            .filter(|(kind, _)| *kind == EntryKind::File)
            .map(|(_, v)| v.clone()))
    }

    fn entries(&self, dir: &str) -> io::Result<Vec<(String, EntryKind)>> {
        let dir = self.follow(dir)?;
        if !dir.is_empty() && !self.entries.contains_key(&dir) {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(self
            .entries
            .iter()
            .filter_map(|(path, (kind, _))| {
                let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
                (parent == dir).then(|| (name.to_owned(), *kind))
            })
            .collect())
    }

    fn patch_directory_id(&self, path: &str) -> io::Result<Option<String>> {
        let id = self.follow(path)?;
        let directory =
            id.is_empty() || matches!(self.entries.get(&id), Some((EntryKind::Directory, _)));
        Ok(directory.then_some(id))
    }

    fn modified(&self, path: &str) -> io::Result<Option<f64>> {
        Ok(self.entries.get(path).map(|_| {
            if self.newer.as_deref() == Some(path) {
                2.0
            } else {
                1.0
            }
        }))
    }

    fn linked(&self, path: &str, read: &mut ReadLinked<'_>) -> io::Result<()> {
        let Some((EntryKind::Link, target)) = self.entries.get(path) else {
            return Ok(());
        };
        let target = std::str::from_utf8(target).unwrap();
        match (&self.outside, target.strip_prefix('/')) {
            (Some(outside), Some(dir)) => read(dir, &**outside),
            _ if self.whole => read(&self.follow(path)?, self),
            _ => Ok(()),
        }
    }

    fn read_link(&self, path: &str) -> io::Result<String> {
        let (kind, data) = &self.entries[path];
        assert_eq!(*kind, EntryKind::Link);
        Ok(String::from_utf8(data.clone()).unwrap())
    }
}
