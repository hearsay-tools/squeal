//! The folders of a look, compared once more at its end (032-1285): every step
//! again without following a link, and each folder opened once. Path order
//! brings a folder right before what is below it, so the way there stays open.
use super::inspect::{Entry, MAX_PARENTS, NOFOLLOW, Root, descend, is_repository, moved, verify};
use rustix::fs::{self, Stat};
use std::{
    ffi::OsStr,
    io,
    os::fd::OwnedFd,
    path::{Path, PathBuf},
};

/// A folder on the way to the ones below it.
struct Step<'a> {
    name: &'a OsStr,
    fd: OwnedFd,
    stat: Stat,
    entered: bool,
}
struct Again<'a> {
    root: &'a Root,
    nested: bool,
    way: Vec<Step<'a>>,
}

/// `folders` in path order. An error if one is not as it was.
pub(super) fn verify_all(root: &Root, nested: bool, folders: &[(PathBuf, Stat)]) -> io::Result<()> {
    let way = Vec::with_capacity(MAX_PARENTS);
    let mut again = Again { root, nested, way };
    for (path, before) in folders {
        again.folder(path, before)?;
    }
    again.leave(0)
}

impl<'a> Again<'a> {
    fn folder(&mut self, path: &'a Path, before: &Stat) -> io::Result<()> {
        let shared = (self.way.iter().zip(path))
            .take_while(|(step, part)| step.name == *part)
            .count();
        self.leave(shared)?;
        // Below the last step that stays open, one after the other.
        let mut deep: Option<OwnedFd> = None;
        for name in path.iter().skip(shared) {
            let last = self.way.last_mut().map(|step| {
                step.entered = true;
                &step.fd
            });
            let dir = deep.as_ref().or(last).unwrap_or(&self.root.fd);
            let Entry::Directory(fd) = descend(dir, name, self.nested)? else {
                return Err(moved());
            };
            if self.way.len() == MAX_PARENTS {
                deep = Some(fd);
                continue;
            }
            self.way.push(Step {
                name,
                stat: fs::fstat(&fd)?,
                fd,
                entered: false,
            });
        }
        let now = match (&deep, self.way.last()) {
            (Some(fd), _) => fs::fstat(fd),
            (None, Some(step)) => Ok(step.stat),
            (None, None) => fs::fstat(&self.root.fd),
        };
        verify(before, now)
    }

    /// Goes back up. What was below a folder was reached through the open
    /// folder, not by its name. So its name is asked once more: what took its
    /// place meanwhile may have left its own times as they are. So may a
    /// repository that began in it.
    fn leave(&mut self, keep: usize) -> io::Result<()> {
        while self.way.len() > keep {
            let step = self.way.pop().unwrap();
            if step.entered {
                let above = self.way.last().map_or(&self.root.fd, |s| &s.fd);
                verify(&step.stat, fs::statat(above, step.name, NOFOLLOW))?;
                if !self.nested && is_repository(&step.fd)? {
                    return Err(moved());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
