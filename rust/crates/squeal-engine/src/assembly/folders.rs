//! 032-613: a folder outside the worktree moved that packages link to. That is
//! no reason to doubt the run of a test that does not use it. And what the runs
//! write there themselves (`install/written.rs`) must not refuse them for good.
use super::*;
use crate::install::{Open, held, is_watched, watch};

#[derive(Default)]
pub(super) struct Linked {
    /// What the last index found installed, apart from what such folders hold.
    install: String,
    /// The files that use a folder, as of the last publication.
    users: HashMap<String, HashSet<FileId>>,
    /// Users of folders that moved since then.
    pub moved: HashSet<FileId>,
}

/// What a run has seen of folders that moved.
#[derive(Default)]
pub(super) struct Moved {
    pub users: HashSet<FileId>,
    /// With the file that changed last in each.
    pub folders: BTreeMap<String, String>,
}

impl WorktreeEngine {
    /// The files that use such a folder, if nothing else about the packages
    /// moved. Their runs are refused, the others stand.
    pub(super) fn only_folders_moved(&mut self) -> Option<HashSet<FileId>> {
        let Moved { users, folders } = self.folders_moved().ok()??;
        for f in &mut self.flights {
            if !matches!(self.config.hosts[f.part], Spec::Js(..)) {
                f.bar_all = true;
            }
            let theirs: Vec<_> = (f.tier.files.iter().copied())
                .filter(|id| users.contains(id))
                .collect();
            if !theirs.is_empty() {
                f.barred.extend(&theirs);
                f.moved.users.extend(theirs);
                f.moved.folders.extend(folders.clone());
            }
        }
        self.linked.moved.extend(&users);
        Some(users)
    }

    fn folders_moved(&self) -> io::Result<Option<Moved>> {
        let Some(index) = &self.inventory.index else {
            return Ok(None);
        };
        if !has_folders(index) || self.install_apart(&self.inventory)? != self.linked.install {
            return Ok(None);
        }
        let mut folders = BTreeMap::new();
        for (project, _, now) in self.installs(&self.inventory, None)? {
            folders.extend(now.moved(&index.projects[project].folders));
        }
        if folders.is_empty() {
            return Ok(None);
        }
        let users = self.users(index, None)?;
        Ok(Some(Moved { users, folders }))
    }

    /// Of this folder, or of all whose content moved.
    fn users(&self, index: &Index, of: Option<&str>) -> io::Result<HashSet<FileId>> {
        let (users, _) = index.users_of_moved(self.reg.env.root(), of)?;
        let id = |at: usize| self.inventory.listed(&index.rows()[at].0);
        Ok(users.into_iter().filter_map(id).collect())
    }

    fn install_apart(&self, of: &Inventory) -> io::Result<String> {
        let installs = self.installs(of, Some(""))?;
        Ok(installs
            .into_iter()
            .map(|(_, text, _)| text + "\n")
            .collect())
    }

    /// Runners keep what they loaded from a folder, so they start again.
    pub(super) fn relist_for_folders(&mut self) {
        self.withdraw_next = true;
        self.restart_hosts();
        self.reconcile();
    }

    /// Before a run of these files. None if a folder that refused runs before
    /// moved since the keys were made: this one would be refused too.
    pub(super) fn open_folders(&mut self, files: &[FileId]) -> Option<Open> {
        let index = self.inventory.index.as_ref()?;
        let folders = index.projects.values().flat_map(|p| &p.folders.read);
        let folders: BTreeMap<_, _> = folders.filter(|(name, _)| is_watched(name)).collect();
        let mut used = vec![];
        for (name, (digest, _)) in folders {
            if !self.linked.users.contains_key(name) {
                // Without it, what the run writes there is somebody else's.
                let users = self.users(index, Some(name)).unwrap_or_default();
                self.linked.users.insert(name.clone(), users);
            }
            let users = &self.linked.users[name];
            if files.iter().any(|id| users.contains(id)) {
                if held(name).ok()? != *digest {
                    return None;
                }
                used.push(name.clone());
            }
        }
        Some(Open::new(used, self.now))
    }

    /// Before the ack of the results of `f`. The files that need only a short
    /// rest, since the runs themselves wrote what refused theirs.
    pub(super) fn close_folders(&mut self, f: &mut Flight) -> Vec<FileId> {
        let learned = std::mem::take(&mut f.open).close(self.now);
        for folder in f.moved.folders.keys() {
            watch(folder, self.now);
        }
        if !learned {
            return vec![];
        }
        self.reconcile(); // for the keys without those files
        f.moved.users.iter().copied().collect()
    }

    /// Before `next` is published. False if its packages change right now.
    pub(super) fn set_install(&mut self, next: &Inventory) -> bool {
        if self.tentative_inventory() {
            return true; // it names no packages yet
        }
        self.linked.users.clear();
        let linked = next.index.as_ref().is_some_and(has_folders);
        let install = linked.then(|| self.install_apart(next)).transpose();
        let moved = install.is_err();
        self.linked.install = install.ok().flatten().unwrap_or_default();
        !moved
    }

    /// What a person should know of links whose folder nobody reads. None
    /// before the first index.
    pub fn unread_links(&self) -> Option<String> {
        let projects = self.inventory.index.as_ref()?.projects.values();
        let refused: BTreeMap<_, _> = projects.flat_map(|p| &p.folders.refused).collect();
        let line = |(folder, link)| {
            format!(
                "Changes in {folder} are not followed, because {link} is a link to a folder \
                 that holds this worktree or your home folder."
            )
        };
        Some(refused.into_iter().map(line).collect::<Vec<_>>().join(" "))
    }
}

fn has_folders(index: &Index) -> bool {
    let mut projects = index.projects.values();
    projects.any(|p| !p.folders.read.is_empty())
}
