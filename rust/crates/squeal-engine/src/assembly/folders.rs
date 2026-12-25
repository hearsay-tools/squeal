//! 032-613: a folder outside the worktree moved that packages link to. That is
//! no reason to doubt the run of a test that does not use it. And what the runs
//! write there themselves (`install/written.rs`) must not refuse them for good.
use super::*;
use crate::install::{Before, Open, held, is_watched, watch};
use std::{collections::BTreeSet, os::unix::fs::MetadataExt};

/// So often runners start again for a folder that moves on and on.
const STARTS: u32 = 3;

#[derive(Default)]
pub(super) struct Linked {
    /// What the last index found installed, apart from what such folders hold.
    install: String,
    /// The files that use a folder, as of the last publication.
    users: HashMap<String, HashSet<FileId>>,
    /// Users of folders that moved since then.
    pub moved: HashSet<FileId>,
    /// What each folder held as the runners started.
    loaded: BTreeMap<String, String>,
    /// How often in a row they were behind.
    behind: u32,
    rewritten: HashMap<TestFileRef, Rewritten>,
}

/// Files that change in the runs of one test, though they hold the same after.
/// The first time, somebody may have saved one and taken that back.
#[derive(Default)]
struct Rewritten {
    /// In the last run, which was refused.
    last: BTreeSet<String>,
    /// In two runs in a row, so the test does it.
    known: BTreeSet<String>,
}

impl Rewritten {
    /// If the run with these stands.
    fn stands(&mut self, mut files: BTreeSet<String>) -> bool {
        if files.is_empty() {
            self.known.clear(); // a test that writes there does it each time
        }
        files.retain(|file| !self.known.contains(file));
        let last = std::mem::take(&mut self.last);
        if files.is_subset(&last) {
            self.known.append(&mut files);
            return true;
        }
        self.last = files;
        false
    }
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
    pub(super) fn open_folders(&mut self, files: &[FileId]) -> Option<(Open, Before)> {
        let index = self.inventory.index.as_ref()?;
        let folders = index.projects.values().flat_map(|p| &p.folders.read);
        let (mut used, mut before) = (vec![], Before::new(self.now));
        for (name, (digest, _)) in folders.collect::<BTreeMap<_, _>>() {
            let held = before.look(name);
            if !is_watched(name) {
                continue;
            }
            if !self.linked.users.contains_key(name) {
                // Without it, what the run writes there is somebody else's.
                let users = self.users(index, Some(name)).unwrap_or_default();
                self.linked.users.insert(name.clone(), users);
            }
            let users = &self.linked.users[name];
            if files.iter().any(|id| users.contains(id)) {
                if held != digest {
                    return None;
                }
                used.push(name.clone());
            }
        }
        Some((Open::new(used, self.now), before))
    }

    /// While runs are open. Somebody who tries something and takes it back
    /// before the run ends is seen here, and nobody takes that for the test's.
    pub(super) fn look_at_folders(&mut self) {
        for f in &mut self.flights {
            f.before.look_again(self.now);
        }
    }

    /// Before the results of the first run are judged. True if some of them
    /// are refused here: a file that the run may have loaded was another one
    /// meanwhile. The runners start again, since they may have kept that.
    pub(super) fn judge_folders(&mut self) -> bool {
        let f = &mut self.flights[0];
        let before = std::mem::take(&mut f.before);
        let (seen, changed) = (before.seen.clone(), before.changed());
        if f.bar_all || changed.is_empty() && self.linked.rewritten.is_empty() {
            return false;
        }
        let index = self.inventory.index.as_ref();
        let users = |name: &str| index.and_then(|index| self.users(index, Some(name)).ok());
        let changed: Vec<_> = (changed.into_iter())
            .map(|(name, files)| (users(&name), name, files))
            .collect();
        let f = &mut self.flights[0];
        let mut refused = false;
        for (id, file) in f.tier.files.iter().zip(&f.files) {
            let (mut moved, mut same) = (false, BTreeSet::new());
            for (users, name, files) in &changed {
                if users.as_ref().is_some_and(|users| !users.contains(id)) {
                    continue;
                }
                moved |= files.is_none();
                if let Some(last) = seen.get(name) {
                    f.moved.users.insert(*id);
                    f.moved.folders.insert(name.clone(), last.clone());
                }
                let files = files.iter().flatten();
                same.extend(files.map(|file| format!("{name}/{file}")));
            }
            let rewritten = &mut self.linked.rewritten;
            if moved {
                rewritten.entry(file.clone()).or_default().last.clear();
            } else if same.is_empty() && !rewritten.contains_key(file)
                || rewritten.entry(file.clone()).or_default().stands(same)
            {
                continue;
            }
            f.barred.insert(*id);
            refused = true;
        }
        refused
    }

    /// Before runners start.
    pub(super) fn note_folders(&mut self) {
        for (folder, holds) in &mut self.linked.loaded {
            *holds = held(folder).unwrap_or_default();
        }
    }

    /// Before keys are published. True if a folder is not as it was when the
    /// runners started. They keep what they loaded then, as Vitest does with
    /// its configuration, so they start again and list once more.
    pub(super) fn runners_are_behind(&mut self, index: &Index) -> bool {
        // Before the first keys nobody knew which folders to look at.
        let began = self.began.as_ref().map(|began| began.at_ms);
        let linked = &mut self.linked;
        let read = index.projects.values().flat_map(|p| &p.folders.read);
        let (mut loaded, mut behind) = (BTreeMap::new(), false);
        for (name, (digest, last)) in read {
            let holds = match linked.loaded.get(name) {
                Some(holds) => holds.clone(),
                None if began.is_some_and(|at| changed_ms(name, last) >= at) => String::new(),
                None => digest.clone(),
            };
            behind |= holds != *digest;
            loaded.insert(name.clone(), holds);
        }
        linked.loaded = loaded;
        linked.behind = if behind { linked.behind + 1 } else { 0 };
        if linked.behind == 0 || linked.behind > STARTS {
            linked.behind = 0;
            return false;
        }
        self.relist_for_folders();
        true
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

/// When this file changed, the last one that did there.
fn changed_ms(folder: &str, file: &str) -> i64 {
    let file = Path::new(folder).join(file).symlink_metadata();
    file.map_or(i64::MAX, |m| m.ctime() * 1_000 + m.ctime_nsec() / 1_000_000)
}

fn has_folders(index: &Index) -> bool {
    let mut projects = index.projects.values();
    projects.any(|p| !p.folders.read.is_empty())
}
