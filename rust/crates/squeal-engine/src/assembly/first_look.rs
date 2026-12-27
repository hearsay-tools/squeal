//! 032-560. The first keys name directories and ignored files that no pass has
//! looked at yet. On a first listing every one of them "moves" at once. This is
//! no news by itself, and starting the runners again for it reads a large
//! repository twice. Only what can have changed after a runner read it is news.
use super::*;
use crate::{
    install::DiskInstall,
    listing::Pass,
    revision::{Content, Update},
};
use squeal_keys::packages::Fingerprints;
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::MetadataExt,
    time::{SystemTime, UNIX_EPOCH},
};

/// Coarse file times and small clock steps. A change this long before the
/// runners started counts as one after it.
const MARGIN_MS: i64 = 2_000;

/// What the worktree was like before its present runners read anything of it.
pub(super) struct Began {
    pub at_ms: i64,
    install: String,
}

/// The installs that the projects in these folders use. One that several share
/// is read once.
fn installs(root: &Path, projects: &[&str]) -> io::Result<Vec<String>> {
    let source = DiskInstall::new(root)?;
    let mut read = Fingerprints::default();
    let projects = projects.iter().map(|p| read.of(&source, p));
    let found = projects.collect::<io::Result<_>>()?;
    source.finish()?;
    Ok(found)
}

/// The fingerprint of the packages of each folder that a project has them from.
pub type Installs = BTreeMap<String, String>;

impl WorktreeEngine {
    /// What all keys of the pending inventory were made with. None if some were
    /// made with packages that a look at this worktree does not find.
    pub fn inventory_installs(&self) -> io::Result<Option<Installs>> {
        let Some(next) = &self.publishing else {
            return Err(io::Error::other("no pending inventory"));
        };
        let projects = &next.index.as_ref().unwrap().projects;
        if next.partial || self.tentative_inventory() || next.install_roots.len() != projects.len()
        {
            return Ok(None);
        }
        let mut found = Installs::new();
        for (project, root) in &next.install_roots {
            let root = match root {
                Some(id) => str::from_utf8(self.ledger.paths().require(*id)?),
                None => Ok(""),
            };
            let installed = &projects[project].installed;
            let root = root.map_err(io::Error::other)?.to_owned();
            if found.entry(root).or_insert_with(|| installed.clone()) != installed {
                return Ok(None);
            }
        }
        Ok(Some(found))
    }

    /// Before the first step: what the stored keys were made with.
    pub fn made_with(&mut self, installs: Option<Installs>) {
        self.before = installs;
    }

    /// A linked install is as the stored keys have it (032-1051). A change
    /// after this read moves the keys of the first inventory, which reads it
    /// again. An error is no yes.
    pub(super) fn installs_stand(&self) -> bool {
        self.before.as_ref().is_some_and(|before| {
            let roots: Vec<_> = before.keys().map(String::as_str).collect();
            let now = installs(self.reg.env.root(), &roots);
            now.is_ok_and(|now| now.iter().eq(before.values()))
        })
    }

    /// Call it before the first of a set of runners can start.
    pub(super) fn note_began(&mut self) {
        let root = self.reg.env.root();
        self.began = installs(root, &[""]).ok().and_then(|mut found| {
            let install = found.pop()?;
            let at = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
            let at_ms = i64::try_from(at.as_millis()).ok()?;
            Some(Began { at_ms, install })
        });
    }

    /// This pass only looks for the first time at what the new keys name, and
    /// the answers of the running sessions still hold. The caller names the
    /// modules whose globs list one of the directories.
    pub(super) fn first_look(&self, pass: &Pass) -> io::Result<bool> {
        let Some(began) = &self.began else {
            return Ok(false);
        };
        // Dirty: somebody asked again after the keys, and the scan is still here.
        if !matches!(self.state, State::Key | State::Dirty)
            || !pass.first_seen()
            || !self.keying.awaits_own_look(&self.ledger)
            || !self.config.hosts.iter().all(|h| matches!(h, Spec::Js(..)))
        {
            return Ok(false);
        }
        let new = |u: &&Update| u.record.is_some() && self.ledger.hash(u.path) == Content::Unknown;
        let mut files = HashSet::new();
        for u in pass.revision().updates().iter().filter(new) {
            let Ok(path) = str::from_utf8(self.ledger.paths().require(u.path)?) else {
                return Ok(false);
            };
            files.insert(path);
        }
        // The store has the same bytes, but at another time or inode. A runner
        // can have read others in between, unless the file is older than it.
        for &id in pass.revision().touched() {
            let path = str::from_utf8(self.ledger.paths().require(id)?).unwrap_or_default();
            if !files.contains(path) || !self.older(began, path)? {
                return Ok(false);
            }
        }
        Ok(!self.unread(&files) && self.unmoved(began, &files)?)
    }

    /// A walk names a file that is there now, and the runner has not read it. So
    /// it was missing then, and what it imports is not in the walk.
    fn unread(&self, files: &HashSet<&str>) -> bool {
        !files.is_empty()
            && self.scan.closures.iter().any(|c| {
                let read = |p: &str| c.imports.iter().flatten().any(|i| &*i.path == p);
                let named = c.paths.iter().map(|p| &**p);
                named.filter(|p| files.contains(p)).any(|p| !read(p))
            })
    }

    /// The packages and the files of each configuration are as the runners found
    /// them. A project with an install of its own has no state from before.
    fn unmoved(&self, began: &Began, files: &HashSet<&str>) -> io::Result<bool> {
        let root = self.reg.env.root();
        let environments = &self.scan.environments;
        let projects = environments.iter().map(|e| e.root.as_deref().unwrap_or(""));
        let now = installs(root, &projects.collect::<Vec<_>>())?;
        if now.iter().any(|i| *i != began.install) {
            return Ok(false);
        }
        for env in environments {
            let named = env.runner.files.iter().map(String::as_str);
            for path in named.filter(|p| files.contains(p)) {
                if !self.older(began, path)? {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// Nothing wrote or replaced this file since the runners began. A program
    /// can set the time of the bytes, but not the other one. What a remote
    /// runner was sent since is then this file too.
    fn older(&self, began: &Began, path: &str) -> io::Result<bool> {
        let root = self.reg.env.root();
        // A renamed folder changes itself, not the files in it.
        let up = Path::new(path).ancestors();
        for part in up.take_while(|p| !p.as_os_str().is_empty()) {
            let m = fs::symlink_metadata(root.join(part))?;
            let ms = |s: i64, ns: i64| s.saturating_mul(1000) + ns / 1_000_000;
            let last = ms(m.ctime(), m.ctime_nsec()).max(ms(m.mtime(), m.mtime_nsec()));
            if last + MARGIN_MS >= began.at_ms {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
