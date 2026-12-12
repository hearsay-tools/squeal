//! The validity harness's writeTree, in memory. All lockfiles in this
//! corpus are written last, so no folder has a later mtime.
use squeal_keys::packages::{EntryKind, InstallSource};
use std::{collections::BTreeMap, io};

#[derive(Default)]
pub struct Tree {
    entries: BTreeMap<String, (EntryKind, Vec<u8>)>,
    pub newer: Option<String>,
}

impl Tree {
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
        Ok(self
            .entries
            .get(path)
            .filter(|(kind, _)| *kind == EntryKind::File)
            .map(|(_, v)| v.clone()))
    }

    fn entries(&self, dir: &str) -> io::Result<Vec<(String, EntryKind)>> {
        if !self.entries.contains_key(dir) {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(self
            .entries
            .iter()
            .filter_map(|(path, (kind, _))| {
                let (parent, name) = path.rsplit_once('/')?;
                (parent == dir).then(|| (name.to_owned(), *kind))
            })
            .collect())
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

    fn read_link(&self, path: &str) -> io::Result<String> {
        let (kind, data) = &self.entries[path];
        assert_eq!(*kind, EntryKind::Link);
        Ok(String::from_utf8(data.clone()).unwrap())
    }
}
