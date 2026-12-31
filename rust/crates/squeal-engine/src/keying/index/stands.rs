//! Whether a key step right after the last one would make the same index
//! (032-559). It compares all that `build` reads, but makes no key.
use super::*;
use crate::{
    install::{DiskInstall, lockfile},
    keying::Observation,
    listing::Listing,
    revision::Content,
};
use squeal_keys::{
    digest::sha1_hex,
    files::{GIT_COMMIT_PATH, GIT_CONFIG_PATH, GIT_HEAD_PATH},
    packages::{InstallSource, installed_dependencies},
};
use squeal_store::layout::git_dir_of;
use std::path::{Path, PathBuf};

/// What a run says where it found no `HEAD`.
pub(crate) const NO_HEAD: &str = "none";

fn git_kind(root: &Path) -> Option<bool> {
    let meta = root.join(".git").symlink_metadata();
    meta.ok().map(|m| m.is_dir())
}

/// Whose settings a key has. The last one of these counts for several keys.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Settings {
    #[default]
    None,
    /// Of a test that a machine runs (`FileKey::there`). Ours never go there, for
    /// they can hold a password. So none ends its result (032-1263).
    Machine,
    Own,
}

/// What a key has beside `HEAD`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Wants {
    pub config: Settings,
    pub commit: bool,
}
impl Wants {
    pub fn and(self, other: Self) -> Self {
        Self {
            config: self.config.max(other.config),
            commit: self.commit || other.commit,
        }
    }
}

/// The settings of the repository.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Config {
    /// `Settings::Machine`
    Machine,
    Own {
        /// What a run here is told (`recorder.cjs`, `configNow`), if `.git` is the
        /// folder. Then it is all that the others say, too.
        here: Option<String>,
        /// The hash of the text, with that of `config.worktree`, wherever they are.
        hash: String,
    },
}

/// The commit of the branch in `HEAD`, by its text alone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Commit {
    pub id: String,
    pub loose: bool,
}

/// What the worktree's `HEAD` says, and the text of a `.git` that is a file.
/// The rest only where a key has it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Head {
    pub text: Arc<str>,
    pub pointer: String,
    pub config: Option<Config>,
    pub commit: Option<Commit>,
}
impl Default for Head {
    fn default() -> Self {
        Self {
            text: NO_HEAD.into(),
            pointer: String::new(),
            config: None,
            commit: None,
        }
    }
}
impl Head {
    /// What cannot be read is none, as the recorder of a run says it.
    pub fn read(root: &Path, wants: Wants) -> Self {
        let dir = git_dir_of(root).ok().flatten();
        let text = |path: &Path| {
            let text = std::fs::read_to_string(path).ok()?;
            Some(text.trim().to_owned())
        };
        let head = dir.as_ref().and_then(|dir| text(&dir.join("HEAD")));
        let head = head.unwrap_or_else(|| NO_HEAD.into());
        let dirs = dir.filter(|_| wants != Wants::default());
        let dirs = dirs.map(|dir| match text(&dir.join("commondir")) {
            Some(to) => (dir.join(to), dir),
            None => (dir.clone(), dir),
        });
        let config = |(common, dir): &(PathBuf, PathBuf)| {
            let hash = |path: &Path| match std::fs::read(path) {
                Ok(bytes) => sha1_hex(&[&bytes]),
                Err(_) => NO_HEAD.into(),
            };
            let own = hash(&common.join("config"));
            let more = hash(&dir.join("config.worktree"));
            let table = common.join("reftable/tables.list").symlink_metadata();
            let (table, linked) = (table.is_ok(), dir != common);
            let folder = git_kind(root) == Some(true);
            let plain = more == NO_HEAD && !table && !linked;
            Config::Own {
                hash: format!("{own} {more} {table}"),
                here: folder.then(|| if plain { own } else { "other".into() }),
            }
        };
        let commit = |(common, _): &(PathBuf, PathBuf)| {
            let name = head.strip_prefix("ref: ").unwrap_or_default();
            let loose = (!name.is_empty()).then(|| text(&common.join(name)));
            let loose = loose.flatten();
            let packed = || {
                let refs = text(&common.join("packed-refs"))?;
                let of = |line: &str| {
                    let (id, at) = line.split_once(' ')?;
                    (at == name).then(|| id.to_owned())
                };
                refs.lines().find_map(of)
            };
            Commit {
                loose: loose.is_some(),
                id: loose.or_else(packed).unwrap_or_else(|| NO_HEAD.into()),
            }
        };
        Self {
            pointer: std::fs::read_to_string(root.join(".git")).unwrap_or_default(),
            config: match wants.config {
                Settings::None => None,
                Settings::Machine => Some(Config::Machine),
                Settings::Own => dirs.as_ref().map(config),
            },
            commit: (dirs.as_ref().filter(|_| wants.commit)).map(commit),
            text: head.into(),
        }
    }

    pub fn wants(&self) -> Wants {
        Wants {
            config: match self.config {
                None => Settings::None,
                Some(Config::Machine) => Settings::Machine,
                Some(Config::Own { .. }) => Settings::Own,
            },
            commit: self.commit.is_some(),
        }
    }

    /// Only that much of it.
    pub fn of(&self, wants: Wants) -> Self {
        Self {
            config: match wants.config {
                Settings::None => None,
                Settings::Machine => Some(Config::Machine),
                Settings::Own => self.config.clone(),
            },
            commit: self.commit.clone().filter(|_| wants.commit),
            ..self.clone()
        }
    }
}

/// What the published keys have of the repository. No watch tells of a change.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyedGit {
    head: Head,
    wants: Wants,
}
impl KeyedGit {
    pub fn stands(&self, root: &Path) -> bool {
        Head::read(root, self.wants) == self.head
    }
    /// The names of what the keys of both have and `later` says otherwise. Only
    /// for a text: a key can differ by more, such as where Git keeps a commit.
    pub fn moved(&self, later: &Self) -> Vec<&'static str> {
        let (a, b) = (&self.head, &later.head);
        let differ = |a: Option<&str>, b: Option<&str>| a.is_some() && b.is_some() && a != b;
        let commit = a.branch() == b.branch() && differ(a.commit_id(), b.commit_id());
        let moved = [
            (differ(a.branch(), b.branch()), GIT_HEAD_PATH),
            (differ(a.settings(), b.settings()), GIT_CONFIG_PATH),
            (commit, GIT_COMMIT_PATH),
        ];
        moved
            .into_iter()
            .filter_map(|(yes, name)| yes.then_some(name))
            .collect()
    }
}

/// What a text may say of it, or none if it is not known for certain.
impl Head {
    /// Empty without a branch. A table of refs has its own `HEAD`.
    fn branch(&self) -> Option<&str> {
        match self.text.strip_prefix("ref: ") {
            Some("refs/heads/.invalid") => None,
            None if &*self.text == NO_HEAD => None,
            name => Some(name.unwrap_or_default()),
        }
    }
    /// The hashes of the two config files.
    fn settings(&self) -> Option<&str> {
        let Some(Config::Own { hash, .. }) = &self.config else {
            return None;
        };
        let (files, _table) = hash.rsplit_once(' ')?;
        (!files.starts_with(NO_HEAD)).then_some(files)
    }
    fn commit_id(&self) -> Option<&str> {
        let id = self.commit.as_ref()?.id.as_str();
        (id != NO_HEAD).then_some(id)
    }
}

impl Index {
    /// Once for each `build`, whose keys all take these answers.
    pub(in crate::keying) fn observe_git(
        &mut self,
        root: &Path,
        wants: Wants,
    ) -> (Option<bool>, Head) {
        self.git = git_kind(root);
        self.head = Head::read(root, wants);
        (self.git, self.head.clone())
    }

    pub(crate) fn keyed_git(&self) -> Option<KeyedGit> {
        (!self.heads.is_empty()).then(|| KeyedGit {
            head: self.head.of(self.wants),
            wants: self.wants,
        })
    }

    /// What the repository says now, if a key here says something else.
    pub(crate) fn switched(&self, root: &Path) -> Option<Head> {
        let keyed = self.keyed_git()?;
        let now = Head::read(root, keyed.wants);
        (now != keyed.head).then_some(now)
    }

    /// For later: does the repository still say what the keys here say?
    pub(crate) fn same_git(&self, root: &Path) -> impl Fn() -> bool + use<> {
        let made = self.keyed_git().map(|keyed| (root.to_owned(), keyed));
        move || made.iter().all(|(root, keyed)| keyed.stands(root))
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
            || self.switched(root).is_some()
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
            if host.elsewhere != project.elsewhere {
                return Ok(false);
            }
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
#[cfg(test)]
mod told;
