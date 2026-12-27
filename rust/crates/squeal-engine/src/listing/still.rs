//! 032-566. Did a folder that a run listed for the first time have the same
//! names from before the launch until now? Was there never a file where it
//! asked for one? The times and inode of a folder change with its names, also
//! when a name comes and goes again, which no later look at the names can tell.
use super::{
    inspect::{Entry, Root},
    path,
    scratch::{Launch, Stamp},
    views::{Directory, bare},
};
use crate::{paths::PathId, revision::Ledger};
use rustix::fs::{Dir, FileType};
use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
};

/// What the disk says now, held against a launch. For one judgement only.
pub(crate) struct Folders<'a> {
    launch: &'a Launch,
    ledger: &'a Ledger,
    root: Root,
    /// The folders that hold a file git lists.
    above: HashSet<&'a Path>,
    times: HashMap<&'a Path, Stamp>,
    same: HashMap<PathBuf, bool>,
    stood: HashMap<Directory, bool>,
}

impl Launch {
    /// `None` proves nothing, as does every error after it.
    pub fn folders<'a>(&'a self, ledger: &'a Ledger) -> Option<Folders<'a>> {
        if self.there.is_some() {
            return None;
        }
        let mut above = HashSet::new();
        for &id in &self.names.members.ids {
            for dir in path(ledger.paths().require(id).ok()?).ancestors().skip(1) {
                // A known folder was added with every folder above it.
                if !above.insert(dir) {
                    break;
                }
            }
        }
        Some(Folders {
            launch: self,
            ledger,
            root: Root::open(&self.root).ok()?,
            above,
            times: self.stamps(),
            same: HashMap::new(),
            stood: HashMap::new(),
        })
    }
}

impl Folders<'_> {
    /// Only a folder that is there, reached without a link, with nothing in it
    /// but files git lists and folders that hold such files.
    pub fn stood(&mut self, dir: Directory) -> bool {
        if let Some(&stood) = self.stood.get(&dir) {
            return stood;
        }
        let stood = self.look(dir).unwrap_or(false);
        self.stood.insert(dir, stood);
        stood
    }

    fn look(&mut self, dir: Directory) -> io::Result<bool> {
        let name = path(bare(self.ledger, dir)?.as_bytes());
        let Entry::Directory(fd) = self.root.inspect(name)? else {
            return Ok(false);
        };
        for item in Dir::read_from(&fd)? {
            let item = item?;
            let entry = item.file_name().to_bytes();
            if matches!(entry, b"." | b"..") || (dir.is_none() && entry == b".git") {
                continue;
            }
            let entry = name.join(path(entry));
            let listed = match item.file_type() {
                // Not a nested repository, which git lists as one name.
                FileType::Directory => self.above.contains(entry.as_path()),
                FileType::RegularFile | FileType::Symlink => {
                    let id = self
                        .ledger
                        .paths()
                        .lookup(entry.as_os_str().as_encoded_bytes());
                    let members = &self.launch.names.members.ids;
                    id.is_some_and(|id| members.binary_search(&id).is_ok())
                }
                _ => false,
            };
            if !listed {
                return Ok(false);
            }
        }
        // The times last: if they are as they were, so were the names just read.
        self.kept(name)
    }

    /// Was there nothing at this name, which has nothing now? The folder it is
    /// missing in must say so.
    pub fn absent(&mut self, file: PathId) -> bool {
        self.missing(file).unwrap_or(false)
    }

    fn missing(&mut self, file: PathId) -> io::Result<bool> {
        let name = path(self.ledger.paths().require(file)?);
        if !matches!(self.root.inspect(name)?, Entry::Missing) {
            return Ok(false);
        }
        for dir in name.ancestors().skip(1) {
            match self.root.inspect(dir)? {
                Entry::Missing => (),
                Entry::Directory(_) => return self.kept(dir),
                _ => break,
            }
        }
        Ok(false)
    }

    /// Did this folder have the names it has now since the launch?
    fn kept(&mut self, name: &Path) -> io::Result<bool> {
        if !self.same(name)? {
            return Ok(false);
        }
        // Another folder may have stood in the place of one of these for a
        // while. It was moved away and back: its times changed, and those of the
        // one above it.
        for dir in name.ancestors() {
            let Some(parent) = dir.parent() else { break };
            if !self.same(parent)? && !self.same(dir)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn same(&mut self, dir: &Path) -> io::Result<bool> {
        if let Some(&same) = self.same.get(dir) {
            return Ok(same);
        }
        let same = match (self.times.get(dir), self.root.inspect(dir)?) {
            (Some(before), Entry::Directory(fd)) => Stamp::of(&fd)? == *before,
            _ => false,
        };
        self.same.insert(dir.to_owned(), same);
        Ok(same)
    }
}
