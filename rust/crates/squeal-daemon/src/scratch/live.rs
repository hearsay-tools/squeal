use super::{
    LAUNCH, LIFETIME, SIDECARS, Scratch, check, create, git, invalid, optional, owner, regular,
};
use squeal_store::{StoreKind, layout};
use std::{
    fs::{self, Metadata},
    io,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Namespace {
    Development,
    Live,
}

impl Namespace {
    pub(super) fn safe_mode(self, stat: &Metadata) -> bool {
        let forbidden = match self {
            Self::Development => 0o022,
            Self::Live => 0o002,
        };
        stat.mode() & forbidden == 0
    }
    pub(super) fn directory(self) -> &'static str {
        match self {
            Self::Development => super::DIRECTORY,
            Self::Live => "squeal",
        }
    }
    pub(super) fn lock(self, name: &'static str) -> &'static str {
        match (self, name) {
            (Self::Live, LAUNCH) => "daemon-launch.lock",
            (Self::Live, LIFETIME) => "daemon-lifetime.lock",
            _ => name,
        }
    }
}

impl Scratch {
    /// Existing live layout. A read-side probe never creates a store or lock.
    pub fn open_live(root: &Path) -> io::Result<Self> {
        Self::live(
            root,
            false,
            std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from),
        )
    }

    /// Use the caller's explicit runtime directory (also for isolated clients).
    pub fn open_live_in(root: &Path, runtime: Option<PathBuf>) -> io::Result<Self> {
        Self::live(root, false, runtime)
    }

    /// Create only missing fixed files. Never truncate or chmod an existing TS store.
    pub fn ensure_live(root: &Path) -> io::Result<Self> {
        Self::live(
            root,
            true,
            std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from),
        )
    }

    pub(crate) fn opted_in(root: &Path) -> io::Result<bool> {
        let ns = Namespace::Live;
        let dir = git::common(root, ns)?.join(ns.directory());
        if optional(&root.join("squeal.config.json"))?.is_some_and(|m| m.is_file()) {
            return Ok(true);
        }
        if optional(&dir)?.is_none() {
            return Ok(false);
        }
        git::directory(&dir, ns)?;
        Ok(optional(&dir.join("store.sqlite"))?.is_some_and(|m| regular(&m)))
    }

    pub fn is_live(&self) -> bool {
        self.ns == Namespace::Live
    }
    pub fn common_dir(&self) -> &Path {
        &self.common
    }

    fn live(root: &Path, ensure: bool, runtime: Option<PathBuf>) -> io::Result<Self> {
        let ns = Namespace::Live;
        let common = git::common(root, ns)?;
        let id = layout::clone_id_of(common.to_str().ok_or_else(|| invalid(&common))?);
        let dir = common.join(ns.directory());
        if ensure
            && let Err(e) = fs::DirBuilder::new().mode(0o700).create(&dir)
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(e);
        }
        let runtime = runtime.filter(|p| {
            p.is_absolute()
                && p.join(format!("squeal/squeal-{id}.sock")).as_os_str().len() < 104
                && git::directory(p, ns).is_ok()
        });
        let identity = inspect(&common, ensure)?;
        let layout = Self {
            ns,
            common,
            id,
            runtime,
            identity,
        };
        layout.socket_path()?;
        Ok(layout)
    }

    pub(super) fn validate_live(&self) -> io::Result<()> {
        check(self.identity == inspect(&self.common, false)?, &self.common)
    }
}

// Stat only on revalidation: opening and closing a DB could release SQLite locks.
// Ignore unrelated TS files (runs, old daemon locks), never follow a DB sidecar.
fn inspect(common: &Path, ensure: bool) -> io::Result<String> {
    let ns = Namespace::Live;
    let dir = common.join(ns.directory());
    let binding = |m: Metadata| format!("{}:{}\n", m.dev(), m.ino());
    let mut identity = binding(fs::symlink_metadata(common)?);
    identity.push_str(&binding(git::directory(&dir, ns)?));
    for kind in StoreKind::ALL {
        for suffix in SIDECARS {
            let path = dir.join(format!("{}{suffix}", kind.file_name()));
            if let Some(stat) = optional(&path)? {
                validate_sidecar(&path, &stat)?;
            }
        }
    }
    for name in StoreKind::ALL
        .into_iter()
        .map(StoreKind::file_name)
        .chain([ns.lock(LAUNCH), ns.lock(LIFETIME)])
    {
        let path = dir.join(name);
        if ensure
            && optional(&path)?.is_none()
            && let Err(e) = create(&path)
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(e);
        }
        let stat = fs::symlink_metadata(&path)?;
        check(regular(&stat) && ns.safe_mode(&stat), &path)?;
        identity.push_str(&binding(stat));
    }
    Ok(identity)
}

fn validate_sidecar(path: &Path, stat: &Metadata) -> io::Result<()> {
    recheck_sidecar(path, stat.clone(), optional)
}

fn recheck_sidecar(
    path: &Path,
    mut stat: Metadata,
    mut lookup: impl FnMut(&Path) -> io::Result<Option<Metadata>>,
) -> io::Result<()> {
    // SQLite can leave a just-unlinked rollback journal visible to lstat with
    // nlink == 0 (same inode) or unlink successive journals during setup.
    // Accept the same detached safe inode (as scratch/mod.rs), and bound
    // rechecks across distinct detached replacements. Never accept an unsafe replacement.
    let safe_detached =
        |m: &Metadata| m.is_file() && m.nlink() == 0 && owner(m) && Namespace::Live.safe_mode(m);
    let mut remaining = 5;
    loop {
        check(
            stat.is_file() && owner(&stat) && Namespace::Live.safe_mode(&stat),
            path,
        )?;
        if stat.nlink() == 1 {
            return Ok(());
        }
        check(stat.nlink() == 0 && remaining > 0, path)?;
        remaining -= 1;
        std::thread::sleep(std::time::Duration::from_millis(1));
        let Some(now) = lookup(path)? else {
            return Ok(());
        };
        if safe_detached(&now) && (stat.dev(), stat.ino()) == (now.dev(), now.ino()) {
            return Ok(());
        }
        stat = now;
    }
}

#[test]
fn unlinked_journal_may_disappear_or_be_recreated_before_recheck() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("lint.sqlite-journal");
    // Pin the unlinked inode to reproduce a lookup racing SQLite's unlink.
    let held = create(&path).unwrap();
    fs::remove_file(&path).unwrap();
    let gone = held.metadata().unwrap();
    assert_eq!(gone.nlink(), 0);
    validate_sidecar(&path, &gone).unwrap();
    let replacement = create(&path).unwrap();
    validate_sidecar(&path, &gone).unwrap();
    replacement
        .set_permissions(fs::Permissions::from_mode(0o602))
        .unwrap();
    assert!(validate_sidecar(&path, &gone).is_err());
    fs::remove_file(&path).unwrap();
    held.set_permissions(fs::Permissions::from_mode(0o602))
        .unwrap();
    assert!(validate_sidecar(&path, &held.metadata().unwrap()).is_err());
}

#[test]
fn symlinked_journal_is_refused_even_as_a_replacement() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("lint.sqlite-journal");
    let held = create(&path).unwrap();
    fs::remove_file(&path).unwrap();
    let target = tmp.path().join("target");
    create(&target).unwrap();
    std::os::unix::fs::symlink(&target, &path).unwrap();
    assert!(validate_sidecar(&path, &fs::symlink_metadata(&path).unwrap()).is_err());
    assert!(validate_sidecar(&path, &held.metadata().unwrap()).is_err());
    fs::remove_file(&path).unwrap();
    fs::hard_link(&target, &path).unwrap();
    assert!(validate_sidecar(&path, &held.metadata().unwrap()).is_err());
}

#[test]
fn consecutive_detached_journals_are_bounded_and_replacements_are_checked() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("store.sqlite-journal");
    let detached_inode = || {
        let f = create(&path).unwrap();
        fs::remove_file(&path).unwrap();
        (f.metadata().unwrap(), f)
    };
    let (same, _hold_same) = detached_inode();
    let mut same_reads = 0;
    recheck_sidecar(&path, same.clone(), |_| {
        same_reads += 1;
        Ok(Some(same.clone()))
    })
    .unwrap();
    assert_eq!(same_reads, 1);

    let chain: Vec<_> = (0..6).map(|_| detached_inode()).collect();
    let replacement = create(&path).unwrap();
    let replay = |detached: usize| {
        let mut reads = 0;
        let result = recheck_sidecar(&path, chain[0].0.clone(), |_| {
            reads += 1;
            if reads <= detached {
                Ok(Some(chain[reads].0.clone()))
            } else {
                replacement.metadata().map(Some)
            }
        });
        (result.is_ok(), reads)
    };
    assert_eq!(replay(4), (true, 5));
    assert_eq!(replay(5), (false, 5));
    fs::hard_link(&path, tmp.path().join("link")).unwrap();
    assert_eq!(replay(2), (false, 3));
}
