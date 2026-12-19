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
                // A WAL may be unlinked between lookup and stat at SQLite close.
                if stat.is_file() && stat.nlink() == 0 && owner(&stat) && optional(&path)?.is_none()
                {
                    continue;
                }
                check(regular(&stat) && ns.safe_mode(&stat), &path)?;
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
