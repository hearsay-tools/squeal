//! 032-1151. `module` takes the whole install fingerprint (or that in the
//! environment). It has no lazy scan of its own. It can also stand for a
//! load under a hidden name like node_modules/.real, where even a dangling
//! package link can leave the fingerprint unchanged. Keep that proof apart
//! from key bytes: no restart, other worktree or restored row can inherit it.
use super::{DiskInstall, FileStat};
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
};

pub(super) type Links = BTreeMap<String, Option<PathBuf>>;

pub(crate) struct Layout {
    lock: Option<String>,
    links: Links,
    roots: Vec<(String, Option<FileStat>)>,
}

impl DiskInstall {
    /// A missing directory can acquire a nearer package. Check each search
    /// directory once, not every package at every possible starting point.
    pub(crate) fn layout<'a>(&self, starts: impl IntoIterator<Item = &'a str>) -> Option<Layout> {
        let mut dirs = HashSet::new();
        for mut dir in starts {
            while dirs.insert(dir) && !dir.is_empty() {
                dir = dir.rsplit_once('/').map_or("", |(p, _)| p);
            }
        }
        let mut paths: Vec<_> = dirs
            .into_iter()
            .map(|dir| {
                if dir.is_empty() {
                    "node_modules".to_owned()
                } else {
                    format!("{dir}/node_modules")
                }
            })
            .collect();
        let lock = self.first_read.get().cloned();
        if let Some(name) = &lock {
            paths.push(name.clone());
            if let Some(dir) = name.strip_suffix(".pnpm/lock.yaml") {
                paths.push(format!("{dir}.modules.yaml"));
            }
        }
        // These are the targets already resolved by the fresh install walk,
        // including npm's links within the worktree. No package walk here.
        let links = self.links.borrow().clone();
        if links.values().any(Option::is_none) {
            return None;
        }
        let mut roots = vec![];
        for path in paths {
            roots.push((path.clone(), self.place(&path)?));
        }
        Some(Layout { lock, links, roots })
    }

    /// A missing location is evidence, an unreadable or dangling one is not.
    /// Failure only refuses the shortcut; do not poison a normal key build.
    fn place(&self, path: &str) -> Option<Option<FileStat>> {
        let here = super::optional(self.root.at(path, false, |_, _, _| Ok(()))).ok()?;
        if here.is_none() {
            return Some(None);
        }
        self.root
            .at(path, true, |_, _, s| FileStat::from_disk(&s))
            .ok()
            .map(Some)
    }
}

impl Layout {
    pub(crate) fn matches(&self, disk: &DiskInstall) -> bool {
        disk.first_read.get() == self.lock.as_ref()
            && *disk.links.borrow() == self.links
            && self
                .roots
                .iter()
                .all(|(path, was)| disk.place(path) == Some(*was))
    }
}
