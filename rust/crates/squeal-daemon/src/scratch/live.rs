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

/// See `Scratch::place`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Place {
    Here,
    Missing,
    /// Another file: a new clone at the same path.
    Another,
}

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

    /// Is there Squeal in `root`, whatever state it is in? Only to say why it
    /// does not work: `opted_in` decides whether to use it.
    pub(crate) fn wanted(root: &Path) -> bool {
        let there = |path: &Path| optional(path).is_ok_and(|m| m.is_some());
        root.join("squeal.config.json").is_file()
            || matches!(layout::resolve_common_dir(root), Ok(Some(common))
                if there(&layout::StorePaths::of(&common).dir.join("store.sqlite")))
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

    /// What is now at the path of the store file this layout was opened with.
    /// The daemon's writer has that file open, so no new one takes its inode.
    /// Any other error, as a mount or a mode gives, proves nothing: `Here`.
    pub(crate) fn place(&self) -> Place {
        if !self.is_live() {
            return Place::Here;
        }
        let path = self
            .common
            .join(self.ns.directory())
            .join(StoreKind::Main.file_name());
        // `inspect` writes the clone, its directory, then the store files.
        let opened = self.identity.lines().nth(2);
        match fs::symlink_metadata(path) {
            Ok(now) if opened == Some(binding(&now).trim_end()) => Place::Here,
            Ok(_) => Place::Another,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                Place::Missing
            }
            Err(_) => Place::Here,
        }
    }

    pub(super) fn validate_live(&self) -> io::Result<()> {
        check(self.identity == inspect(&self.common, false)?, &self.common)
    }
}

fn binding(m: &Metadata) -> String {
    format!("{}:{}\n", m.dev(), m.ino())
}

// Stat only on revalidation: opening and closing a DB could release SQLite locks.
// Ignore unrelated TS files (runs, old daemon locks), never follow a DB sidecar.
fn inspect(common: &Path, ensure: bool) -> io::Result<String> {
    let ns = Namespace::Live;
    let dir = common.join(ns.directory());
    let mut identity = binding(&fs::symlink_metadata(common)?);
    identity.push_str(&binding(&git::directory(&dir, ns)?));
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
        identity.push_str(&binding(&stat));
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

#[test]
fn only_a_missing_or_another_store_file_proves_that_the_clone_is_gone() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempfile::tempdir().unwrap();
    let tmp = tmp.path().canonicalize().unwrap();
    let root = tmp.join("clone");
    let clone = || {
        fs::create_dir(&root).unwrap();
        for dir in [".git", ".git/objects", ".git/refs"] {
            fs::create_dir(root.join(dir)).unwrap();
        }
        fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    };
    clone();
    let opened = Scratch::live(&root, true, Some(tmp.clone())).unwrap();
    assert_eq!(opened.place(), Place::Here);
    // A read or a write does not make it another file.
    fs::write(root.join(".git/squeal/store.sqlite"), "x").unwrap();
    assert_eq!(opened.place(), Place::Here);

    // A tree that cannot be read may still be there. (Root reads it.)
    let mode = |m| fs::set_permissions(root.join(".git"), fs::Permissions::from_mode(m));
    mode(0o000).unwrap();
    assert_eq!(opened.place(), Place::Here);
    mode(0o755).unwrap();

    let aside = tmp.join("aside");
    fs::rename(&root, &aside).unwrap();
    assert_eq!(opened.place(), Place::Missing);
    fs::write(&root, "").unwrap();
    assert_eq!(opened.place(), Place::Missing, "a file, not a directory");
    fs::remove_file(&root).unwrap();
    clone();
    assert_eq!(opened.place(), Place::Missing, "not used yet");
    Scratch::live(&root, true, Some(tmp.clone())).unwrap();
    assert_eq!(opened.place(), Place::Another);
    fs::remove_dir_all(&root).unwrap();
    fs::rename(&aside, &root).unwrap();
    assert_eq!(opened.place(), Place::Here, "renamed back");
}
