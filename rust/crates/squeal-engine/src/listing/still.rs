//! 032-566. Was there never a file where a run did not find one? The times and
//! inode of a folder change with its names, also when a name comes and goes
//! again, which no later look at the names can tell. See "A file that a run did
//! not find" in NOTES.md.
use super::{
    inspect::{Entry, Root},
    path,
    scratch::{Launch, Stamp},
};
use crate::{paths::PathId, revision::Ledger};
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};

/// What the disk says now, held against a launch. For one judgement only.
pub(crate) struct Folders<'a> {
    ledger: &'a Ledger,
    root: Root,
    times: HashMap<&'a Path, Stamp>,
    same: HashMap<PathBuf, bool>,
}

impl Launch {
    /// `None` proves nothing, as does every error after it.
    pub fn folders<'a>(&'a self, ledger: &'a Ledger) -> Option<Folders<'a>> {
        Some(Folders {
            ledger,
            root: Root::open(&self.root).ok()?,
            times: self.stamps(),
            same: HashMap::new(),
        })
    }
}

impl Folders<'_> {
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
