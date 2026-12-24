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
    fs,
    os::unix::fs::MetadataExt,
    time::{SystemTime, UNIX_EPOCH},
};

/// Coarse file times and small clock steps. A change this long before the
/// runners started counts as one after it.
const MARGIN_MS: i64 = 2_000;

/// What the worktree was like before its present runners read anything of it.
pub(super) struct Began {
    at_ms: i64,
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

impl WorktreeEngine {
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
        Ok(!self.unread(&files) && self.unmoved(began, &files)?)
    }

    /// A walk names a file that is there now, and the runner has not read it. So
    /// it was missing then, and what it imports is not in the walk.
    fn unread(&self, files: &HashSet<&str>) -> bool {
        !files.is_empty()
            && self.scan.closures.iter().any(|c| {
                let read = |p: &str| c.imports.iter().flatten().any(|i| i.path == p);
                let named = c.paths.iter().map(String::as_str);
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
                // A renamed folder changes itself, not the files in it.
                let up = Path::new(path).ancestors();
                for part in up.take_while(|p| !p.as_os_str().is_empty()) {
                    let m = fs::symlink_metadata(root.join(part))?;
                    let ms = m.ctime().saturating_mul(1000) + m.ctime_nsec() / 1_000_000;
                    if ms + MARGIN_MS >= began.at_ms {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(true)
    }
}
