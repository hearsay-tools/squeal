//! 032-1224: where the clone of a running daemon is now. Its own open lock
//! tells: a command line still names the path of a clone that was deleted,
//! renamed or replaced.
use super::*;
use std::io;

/// Nothing is at `path`. Any other error, as a mode or a mount gives, proves
/// nothing.
pub(in crate::update) fn absent(path: &Path) -> bool {
    path.symlink_metadata().is_err_and(|e| {
        matches!(
            e.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
        )
    })
}

/// Linux adds this to the name of an open file without a path.
pub(super) fn name(open: &str) -> (&str, bool) {
    match open.strip_suffix(" (deleted)") {
        Some(path) => (path, true),
        None => (open, false),
    }
}

/// Whether a store that is still there is open. Then its clone is too, even if
/// someone deleted a lock file.
fn stored(open: &[String]) -> bool {
    open.iter().any(|file| {
        let (path, unlinked) = name(file);
        !unlinked && path.ends_with("/squeal/store.sqlite") && !absent(Path::new(path))
    })
}

/// The lock a daemon holds while it runs, below the common directory.
pub(super) fn lock(kind: Kind, root: &Path) -> PathBuf {
    match kind {
        Kind::Ts => {
            let id = layout::worktree_id_of_real_path(&root.to_string_lossy());
            PathBuf::from(format!("squeal/locks/{id}.sqlite"))
        }
        Kind::Store => "squeal/locks/store-code.sqlite".into(),
        Kind::Native => "squeal/daemon-lifetime.lock".into(),
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct Place {
    pub common: PathBuf,
    pub deleted: bool,
    /// Its lock is open in this process.
    pub held: bool,
}

impl Host {
    /// The store directory of the lock that this daemon has open.
    pub(in crate::update) fn store_dir(&self, p: &Active) -> Option<PathBuf> {
        let lock = lock(p.kind, &p.root);
        let up = lock.components().count() - 1;
        let open = self.ps.open_locks(p.pid as f64, &|file| {
            Path::new(name(file).0).ends_with(&lock)
        })?;
        let (path, _) = open.first()?;
        Path::new(name(path).0).ancestors().nth(up).map(Into::into)
    }
    /// `known` is the common directory by the command line. None: neither that
    /// nor an open lock names one.
    pub(super) fn place(
        &self,
        pid: f64,
        kind: Kind,
        root: &Path,
        known: Option<&Path>,
    ) -> Result<Option<Place>> {
        let lock = lock(kind, root);
        let find = |open: &[String]| {
            open.iter().find_map(|file| {
                let (path, unlinked) = name(file);
                let path = Path::new(path);
                let depth = lock.components().count();
                let common = path
                    .ends_with(&lock)
                    .then(|| path.ancestors().nth(depth))??;
                Some(Place {
                    common: common.into(),
                    deleted: (unlinked || absent(path)) && !stored(open),
                    held: true,
                })
            })
        };
        let place = |common: &Path, deleted, held| {
            Ok(Some(Place {
                common: common.into(),
                deleted,
                held,
            }))
        };
        let open = self.ps.fds(pid).filter(|open| !open.is_empty());
        // Also when a new clone is at the path already.
        if let Some(held) = open.as_deref().and_then(find).filter(|held| held.deleted) {
            return place(known.unwrap_or(&held.common), true, true);
        }
        if let Some(common) = known.filter(|common| !absent(&common.join(&lock))) {
            return place(common, false, false);
        }
        // macOS shows open files only through lsof, which is slow.
        let open = open.or_else(|| {
            let files = self.ps.open_locks(pid, &|_| true)?;
            Some(files.into_iter().map(|(path, _)| path).collect())
        });
        let open = open.filter(|open: &Vec<String>| !open.is_empty());
        match (open.as_deref().and_then(find), known) {
            (Some(held), None) => Ok(Some(held)),
            (Some(held), Some(common)) if held.deleted => place(common, true, true),
            (Some(held), Some(common)) if held.common == common => place(common, false, true),
            (Some(held), Some(common)) => {
                let now = held.common.parent().unwrap_or(&held.common);
                Err(format!(
                    "PID {pid}: {} {}: its repository is now at {}. The daemon of a moved repository ends within seconds: retry then. Nothing changed.",
                    kind.name(),
                    common.display(),
                    now.display()
                )
                .into())
            }
            // One that serves holds its lock, so that file is gone.
            (None, _)
                if open.as_deref().is_some_and(|open| !stored(open))
                    && (absent(known.unwrap_or(root))
                        || known.is_some_and(|c| self.endpoint(kind, own(kind, root, c)).exists())) =>
            {
                place(known.unwrap_or(root), true, false)
            }
            (None, Some(common)) if !absent(common) => place(common, false, false),
            (None, Some(common)) => Err(format!(
                "PID {pid}: {} {}: cannot inspect its open files, and its repository is not there. Retry in a few seconds. Nothing changed.",
                kind.name(),
                common.display()
            )
            .into()),
            (None, None) => Ok(None),
        }
    }
}

/// What the socket of a daemon is named after.
fn own<'a>(kind: Kind, root: &'a Path, common: &'a Path) -> &'a Path {
    if kind == Kind::Ts { root } else { common }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{host, repo};
    use super::*;

    const BIN: &str = "/p/squeal";

    fn native(home: &Path, common: &Path, open: Option<&str>) -> Result<Vec<Active>> {
        let args = [BIN, "--serve-live", common.to_str().unwrap()];
        host(home, "squeal", &args, open.map(Path::new)).discover()
    }

    #[test]
    fn the_open_lock_tells_a_deleted_clone_from_a_moved_one() {
        for (open, there, expected) in [
            // Deleted, and maybe cloned again without Squeal.
            (
                Some("old/.git/squeal/daemon-lifetime.lock (deleted)"),
                false,
                Ok(true),
            ),
            (
                Some("old/.git/squeal/daemon-lifetime.lock (deleted)"),
                true,
                Ok(true),
            ),
            // Moved, then deleted.
            (
                Some("else/.git/squeal/daemon-lifetime.lock (deleted)"),
                false,
                Ok(true),
            ),
            (
                Some("work tree/.git/squeal/daemon-lifetime.lock"),
                false,
                Err("is now at"),
            ),
            (None, false, Err("cannot inspect its open files")),
        ] {
            let tmp = repo();
            let home = tmp.path();
            let lock = home.join("work tree/.git/squeal/daemon-lifetime.lock");
            fs::create_dir(lock.parent().unwrap()).unwrap();
            fs::write(lock, "").unwrap();
            let common = home.join("old/.git");
            if there {
                fs::create_dir_all(&common).unwrap();
            }
            let open = open.map(|name| home.join(name).to_str().unwrap().to_owned());
            // A daemon whose program is no longer there needs its lock.
            let found = native(home, &common, open.as_deref());
            match expected {
                Ok(deleted) => {
                    let found = found.unwrap();
                    assert_eq!(found.len(), 1, "{open:?}");
                    assert_eq!((&found[0].common, found[0].deleted), (&common, deleted));
                    assert!(found[0].line().ends_with("old/.git (deleted)"));
                }
                Err(part) => {
                    let error = found.unwrap_err().to_string();
                    assert!(error.contains(part), "{error}");
                    assert!(error.contains(common.to_str().unwrap()), "{error}");
                }
            }
        }
    }

    #[test]
    fn a_deleted_lock_beside_a_store_is_no_deleted_clone() {
        let tmp = repo();
        let home = tmp.path();
        let common = home.join("work tree/.git");
        fs::create_dir(common.join("squeal")).unwrap();
        let store = common.join("squeal/store.sqlite");
        fs::write(&store, "").unwrap();
        let lock = common.join("squeal/daemon-lifetime.lock");
        let args = [BIN, "--serve-live", common.to_str().unwrap()];
        let open = format!("{} (deleted)", lock.display());
        let host = host(home, "squeal", &args, Some(Path::new(&open)));
        assert!(host.discover().unwrap()[0].deleted);
        let fd = home.join(format!("proc/{}/fd/4", std::process::id()));
        std::os::unix::fs::symlink(&store, fd).unwrap();
        assert!(!host.discover().unwrap()[0].deleted);
    }

    #[test]
    fn a_moved_clone_of_another_installation_holds_nothing_up() {
        let tmp = repo();
        let home = tmp.path();
        let lock = home.join("work tree/.git/squeal/daemon-lifetime.lock");
        fs::create_dir(lock.parent().unwrap()).unwrap();
        fs::write(&lock, "").unwrap();
        let common = home.join("old/.git");
        let args = [BIN, "--serve-live", common.to_str().unwrap()];
        let mut host = host(home, "squeal", &args, Some(&lock));
        assert!(host.discover().is_err());
        host.private_home = Some(home.join("separate"));
        assert_eq!(host.discover().unwrap(), []);
    }

    #[test]
    fn a_stable_daemon_of_a_deleted_worktree_names_its_clone_by_its_lock() {
        let tmp = repo();
        let home = tmp.path();
        let root = home.join("deleted tree");
        let lock = home.join("work tree/.git").join(lock(Kind::Ts, &root));
        let args = ["node", "/p/squeal.mjs", "daemon", root.to_str().unwrap()];
        for deleted in [false, true] {
            let _ = fs::remove_dir_all(home.join("proc"));
            let open = if deleted {
                format!("{} (deleted)", lock.display())
            } else {
                fs::create_dir_all(lock.parent().unwrap()).unwrap();
                fs::write(&lock, "").unwrap();
                lock.to_str().unwrap().to_owned()
            };
            let found = host(home, "node", &args, Some(Path::new(&open)));
            let found = found.discover().unwrap();
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].root, root);
            assert_eq!(found[0].common, home.join("work tree/.git"));
            assert_eq!(found[0].deleted, deleted);
        }
    }
}
