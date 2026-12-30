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
use std::path::Path;

fn git_kind(root: &Path) -> Option<bool> {
    let meta = root.join(".git").symlink_metadata();
    meta.ok().map(|m| m.is_dir())
}

impl Index {
    /// Once for each `build`, whose keys all take this answer.
    pub(in crate::keying) fn observe_git(&mut self, root: &Path) -> Option<bool> {
        self.git = git_kind(root);
        self.git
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
        if !self.fresh(ledger)
            || self.git != git_kind(root)
            || !self.projects.values().all(|p| p.outside_stands(listing))
        {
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
