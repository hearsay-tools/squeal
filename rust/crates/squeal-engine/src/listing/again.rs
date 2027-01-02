//! The folders of a look, compared once more at its end (032-1285): every step
//! again without following a link, and each folder opened once. Path order
//! brings a folder right before what is below it, so the way there stays open.
//! The folders that tests list are asked in the same way (`trees.rs`, 032-1306).
use super::inspect::{Entry, MAX_PARENTS, NOFOLLOW, Root, descend, is_repository, leaf, moved};
use rustix::fs::{self, Stat};
use std::{
    ffi::OsStr,
    io,
    os::fd::OwnedFd,
    path::{Path, PathBuf},
};

/// What a folder with a repository of its own is to the walk.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Nested {
    /// Another thing than the folder that was there.
    Boundary,
    /// Like any other: only exact inputs in it are asked for.
    Entered,
    /// Entered, and `Way::nested` says so.
    Told,
}

/// A folder on the way to the ones below it.
struct Step<'a> {
    name: &'a OsStr,
    fd: OwnedFd,
    stat: Stat,
    entered: bool,
    repository: bool,
}
pub(super) struct Way<'a> {
    root: &'a Root,
    rule: Nested,
    way: Vec<Step<'a>>,
    /// Below the last step that stays open, and if that is a repository.
    deep: Option<(OwnedFd, bool)>,
}

/// `folders` in path order. An error if one is not as it was.
pub(super) fn verify_all(root: &Root, nested: bool, folders: &[(PathBuf, Stat)]) -> io::Result<()> {
    let rule = if nested {
        Nested::Entered
    } else {
        Nested::Boundary
    };
    let mut again = Way::new(root, rule);
    for (path, before) in folders {
        again.folder(path, before)?;
    }
    again.end()
}

impl<'a> Way<'a> {
    pub fn new(root: &'a Root, rule: Nested) -> Self {
        Self {
            root,
            rule,
            way: Vec::with_capacity(MAX_PARENTS),
            deep: None,
        }
    }

    fn folder(&mut self, path: &'a Path, before: &Stat) -> io::Result<()> {
        if self.enter(path)?.is_some() {
            return Err(moved());
        }
        let now = match (&self.deep, self.way.last()) {
            (Some((fd, _)), _) => fs::fstat(fd),
            (None, Some(step)) => Ok(step.stat),
            (None, None) => fs::fstat(&self.root.fd),
        };
        self.root.same(before, now)
    }

    /// The folder that `enter` came to, which can be the worktree itself.
    pub fn here(&self) -> &OwnedFd {
        let last = || self.way.last().map_or(&self.root.fd, |step| &step.fd);
        self.deep.as_ref().map_or_else(last, |(fd, _)| fd)
    }

    /// Whether that one is in a repository of its own, or is one.
    pub fn nested(&self) -> bool {
        self.deep.as_ref().is_some_and(|deep| deep.1) || self.way.iter().any(|s| s.repository)
    }

    /// Goes to the next folder in path order. Else what is there, or in its way.
    pub fn enter(&mut self, path: &'a Path) -> io::Result<Option<Entry>> {
        let shared = (self.way.iter().zip(path))
            .take_while(|(step, part)| step.name == *part)
            .count();
        self.leave(shared)?;
        let mut names = path.iter().skip(shared).peekable();
        while let Some(name) = names.next() {
            let last = self.way.last_mut().map(|step| {
                step.entered = true;
                &step.fd
            });
            let deep = self.deep.as_ref().map(|(fd, _)| fd);
            let dir = deep.or(last).unwrap_or(&self.root.fd);
            let fd = match descend(dir, name, self.rule != Nested::Boundary)? {
                Entry::Directory(fd) => fd,
                // A link and a file of that name are different answers.
                _ if self.rule == Nested::Told && names.peek().is_none() => {
                    return leaf(dir, name, true).map(Some);
                }
                boundary => return Ok(Some(boundary)),
            };
            let repository = self.rule == Nested::Told && is_repository(&fd)?;
            if self.way.len() == MAX_PARENTS {
                let above = self.deep.as_ref().is_some_and(|deep| deep.1);
                self.deep = Some((fd, above || repository));
                continue;
            }
            self.way.push(Step {
                name,
                stat: fs::fstat(&fd)?,
                fd,
                entered: false,
                repository,
            });
        }
        Ok(None)
    }

    /// Nothing that was asked counts before this.
    pub fn end(mut self) -> io::Result<()> {
        self.leave(0)
    }

    /// Goes back up. What was below a folder was reached through the open
    /// folder, not by its name. So its name is asked once more: what took its
    /// place meanwhile may have left its own times as they are. So may a
    /// repository that began in it.
    fn leave(&mut self, keep: usize) -> io::Result<()> {
        self.deep = None;
        while self.way.len() > keep {
            let step = self.way.pop().unwrap();
            if step.entered {
                let above = self.way.last().map_or(&self.root.fd, |s| &s.fd);
                let now = fs::statat(above, step.name, NOFOLLOW);
                self.root.same(&step.stat, now)?;
                if self.rule != Nested::Entered && is_repository(&step.fd)? != step.repository {
                    return Err(moved());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
