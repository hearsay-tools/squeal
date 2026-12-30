//! Whether a key step right after the last one would make the same index
//! (032-559). It compares all that `build` reads, but makes no key.
use super::*;
use crate::{
    install::{DiskInstall, lockfile},
    keying::Observation,
    listing::Listing,
    revision::Content,
};
use squeal_keys::packages::{InstallSource, installed_dependencies};
use squeal_store::layout::git_dir_of;
use std::path::Path;

/// What a run says where it found no `HEAD`.
pub(crate) const NO_HEAD: &str = "none";

fn git_kind(root: &Path) -> Option<bool> {
    let meta = root.join(".git").symlink_metadata();
    meta.ok().map(|m| m.is_dir())
}

/// What the worktree's `HEAD` says, and the text of a `.git` that is a file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Head {
    pub text: Arc<str>,
    pub pointer: String,
}
impl Default for Head {
    fn default() -> Self {
        Self {
            text: NO_HEAD.into(),
            pointer: String::new(),
        }
    }
}
impl Head {
    /// One that cannot be read is none, as the recorder of a run says it.
    pub fn read(root: &Path) -> Self {
        let text = || std::fs::read_to_string(git_dir_of(root).ok()??.join("HEAD")).ok();
        Self {
            pointer: std::fs::read_to_string(root.join(".git")).unwrap_or_default(),
            text: text().as_deref().map_or(NO_HEAD, str::trim).into(),
        }
    }
}

impl Index {
    /// Once for each `build`, whose keys all take these answers.
    pub(in crate::keying) fn observe_git(&mut self, root: &Path) -> (Option<bool>, Head) {
        self.git = git_kind(root);
        self.head = Head::read(root);
        (self.git, self.head.clone())
    }

    /// What `HEAD` says now, if a key here says something else.
    pub(crate) fn switched(&self, root: &Path) -> Option<Head> {
        let now = (!self.heads.is_empty()).then(|| Head::read(root));
        now.filter(|now| *now != self.head)
    }

    /// For later: does `HEAD` still say what the keys here say?
    pub(crate) fn same_branch(&self, root: &Path) -> impl Fn() -> bool + use<> {
        let made = (!self.heads.is_empty()).then(|| (root.to_owned(), self.head.clone()));
        move || made.iter().all(|(root, head)| Head::read(root) == *head)
    }

    /// `read` is what made this index, and the caller has just compared the
    /// ledger with the disk. What is left is what `build` reads beside the
    /// ledger: `.git`, the install, and the paths that the ledger holds as
    /// absent, which may only be outside git's scope, or a directory that
    /// `listing` knows of. `Keying::stands` has the git names. False when in
    /// doubt.
    pub(in crate::keying) fn stands(
        &self,
        ledger: &Ledger,
        listing: &Listing,
        read: &Observation<'_>,
    ) -> io::Result<bool> {
        let root = listing.root();
        if !self.fresh(ledger) || self.git != git_kind(root) || self.switched(root).is_some() {
            return Ok(false);
        }
        let source = DiskInstall::new(root)?;
        for &id in self.readers.keys() {
            let moved = match ledger.hash(id) {
                Content::Present(_) => false,
                // Known to be there when the keys were made (032-767).
                Content::Absent if self.beyond.contains(&id) => false,
                // The ledger holds a lockfile behind a link as absent, and
                // `installs_stand` compares it (032-603).
                Content::Absent => {
                    let path = path(ledger, id)?;
                    let there = !lockfile(path) && source.modified(path)?.is_some();
                    there != listing.stands(id) || there && !source.is_directory(path)?
                }
                Content::Unknown => true,
            };
            if moved {
                return Ok(false);
            }
        }
        source.finish()?;
        self.installs_stand(ledger, root, read)
    }

    /// The same lookups as in `build`, in the same order: they are lazy, and
    /// one may decide what a later one says.
    fn installs_stand(
        &self,
        ledger: &Ledger,
        root: &Path,
        read: &Observation<'_>,
    ) -> io::Result<bool> {
        let producers = read.bindings(root)?;
        if read.environments.len() != self.projects.len() || read.closures.len() != self.files.len()
        {
            return Ok(false);
        }
        for host in read.environments {
            let name = host.runner.project.as_str();
            let (Some(project), Some(producer)) = (self.projects.get(name), producers.get(name))
            else {
                return Ok(false);
            };
            if let Some(hash) = &producer.identity.native_install {
                if *hash != project.installed {
                    return Ok(false);
                }
                continue;
            }
            let source = DiskInstall::new(root)?;
            let deps = installed_dependencies(&source, host.root.as_deref().unwrap_or(""))?;
            if deps.fingerprint != project.installed
                || deps.note != project.note
                || deps.patches != project.patches
            {
                return Ok(false);
            }
            let mut keys = deps.dependency_keys(host.packages.as_ref());
            let environment = &project.environment.descriptor;
            let mut same = keys.environment == environment.installed_dependencies;
            for c in read.closures.iter().filter(|c| c.test_file.project == name) {
                let segment = keys.of(c.packages.as_ref());
                let key = self.get(ledger, &c.test_file);
                same &= key.is_some_and(|k| k.dependencies == segment);
            }
            drop(keys);
            source.finish()?;
            if !same {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests;
