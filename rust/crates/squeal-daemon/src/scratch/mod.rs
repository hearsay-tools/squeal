//! Live and explicitly initialized development layouts. Call a path accessor immediately before **each** open.
//! A returned path is not a capability against a concurrent same-user rename.
//! See NOTES.md for the private-directory trust boundary.

mod again;
mod git;
mod live;
mod log;
mod slow;
pub(crate) use again::private_again;
use live::Namespace;
pub(crate) use live::Place;
#[cfg(test)]
pub(crate) use log::BLOCKED;
pub(crate) use slow::{Held, Start};
mod socket;

use rustix::process::geteuid;
use squeal_store::{StoreKind, layout};
use std::fs::{self, DirBuilder, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

const DIRECTORY: &str = "squeal-dev";
const MARKER: &str = "development-v1";
const LAUNCH: &str = "launch.lock";
const LIFETIME: &str = "lifetime.lock";
/// See `crate::walks`.
const WALKS: &str = "walks";
const SIDECARS: [&str; 3] = ["-wal", "-shm", "-journal"];

#[derive(Clone, Debug)]
pub struct Scratch {
    ns: Namespace,
    common: PathBuf,
    /// The caller's `XDG_RUNTIME_DIR`, and the same when it can be used.
    asked: Option<PathBuf>,
    runtime: Option<PathBuf>,
    id: String,
    identity: String,
    /// Only the serving owner sets this. A CLI snapshot must not mark a store.
    pub(crate) damaged: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

impl Scratch {
    /// Explicit opt-in only. Never adopt or repair an existing directory.
    pub fn initialize(root: &Path) -> io::Result<Self> {
        let common = git::common(root, Namespace::Development)?;
        let dir = common.join(DIRECTORY);
        reject_live_aliases(&common)?;
        DirBuilder::new().mode(0o700).create(&dir)?;
        private_dir(&dir)?;
        for name in fixed_files() {
            create(&dir.join(name))?;
        }
        let scratch = Self::inspect(common)?;
        let mut marker = create(&dir.join(MARKER))?;
        marker.write_all(scratch.identity.as_bytes())?;
        marker.sync_all()?;
        Self::open(root)
    }

    /// Check an already initialized clone. No database or lock creation here.
    pub fn open(root: &Path) -> io::Result<Self> {
        let scratch = Self::inspect(git::common(root, Namespace::Development)?)?;
        scratch.verify_marker()?;
        scratch.socket_path()?;
        Ok(scratch)
    }

    pub fn clone_id(&self) -> &str {
        &self.id
    }

    /// Registration must also prove a genuine backlink from this very clone.
    pub fn validate_root(&self, root: &Path) -> io::Result<()> {
        check(git::common(root, self.ns)? == self.common, root)?;
        self.validate()
    }

    pub fn database(&self, kind: StoreKind) -> io::Result<PathBuf> {
        self.validate()?;
        Ok(self.common.join(self.ns.directory()).join(kind.file_name()))
    }

    /// The folder of the walks that worktrees share. It may not be there yet.
    pub(crate) fn walks(&self) -> io::Result<PathBuf> {
        self.validate()?;
        Ok(self.common.join(self.ns.directory()).join(WALKS))
    }

    pub fn launch_lock(&self) -> io::Result<PathBuf> {
        self.validate()?;
        Ok(self
            .common
            .join(self.ns.directory())
            .join(self.ns.lock(LAUNCH)))
    }

    pub fn lifetime_lock(&self) -> io::Result<PathBuf> {
        self.validate()?;
        Ok(self
            .common
            .join(self.ns.directory())
            .join(self.ns.lock(LIFETIME)))
    }

    pub fn socket(&self) -> io::Result<PathBuf> {
        self.validate()?;
        self.socket_path()
    }

    fn validate(&self) -> io::Result<()> {
        #[cfg(test)]
        PROOFS.set(PROOFS.get() + 1);
        git::validate(&self.common, self.ns)?;
        if self.ns == Namespace::Live {
            return self.validate_live();
        }
        let now = Self::inspect(self.common.clone())?;
        check(now.identity == self.identity, &self.common)?;
        self.verify_marker()
    }

    fn verify_marker(&self) -> io::Result<()> {
        let path = self.common.join(DIRECTORY).join(MARKER);
        let marker = text(&path, 512, |m| private(m, 0o600))?;
        check(marker == self.identity, &path)
    }

    // Stat, never open/close, database files here: closing an unrelated fd
    // could release this process's SQLite POSIX locks.
    fn inspect(common: PathBuf) -> io::Result<Self> {
        reject_live_aliases(&common)?;
        let id = layout::clone_id_of(common.to_str().ok_or_else(|| invalid(&common))?);
        let dir = common.join(DIRECTORY);
        let mut identity = format!("squeal-dev-v5 {id}\n");
        let binding = |m: Metadata| format!("{}:{}\n", m.dev(), m.ino());
        identity.push_str(&binding(fs::symlink_metadata(&common)?));
        identity.push_str(&binding(private_dir(&dir)?));
        for name in fixed_files() {
            identity.push_str(&binding(private_file(&dir.join(name))?));
        }
        validate_entries(&dir)?;
        Ok(Self {
            ns: Namespace::Development,
            asked: None,
            runtime: None,
            common,
            id,
            identity,
            damaged: None,
        })
    }
}

#[cfg(test)]
thread_local!(pub(crate) static PROOFS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

fn fixed_files() -> impl Iterator<Item = &'static str> {
    StoreKind::ALL
        .into_iter()
        .map(StoreKind::file_name)
        .chain([LAUNCH, LIFETIME])
}

// Only the marker, the five fixed files, the folder of walks and SQLite's transient sidecars.
// A sidecar may disappear between readdir and stat. Unknown names, including
// alternate spellings on a case-insensitive filesystem, are not ours to adopt.
fn validate_entries(dir: &Path) -> io::Result<()> {
    const MAX: usize = 4 + StoreKind::ALL.len() * (1 + SIDECARS.len());
    for (index, entry) in fs::read_dir(dir)?.enumerate() {
        check(index < MAX, dir)?;
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_str().ok_or_else(|| invalid(&entry.path()))?;
        if name == MARKER || fixed_files().any(|file| file == name) {
            continue;
        }
        if name == WALKS {
            private_dir(&entry.path())?;
            continue;
        }
        let is_sidecar = StoreKind::ALL.into_iter().any(|kind| {
            name.strip_prefix(kind.file_name())
                .is_some_and(|suffix| SIDECARS.contains(&suffix))
        });
        let path = entry.path();
        check(is_sidecar, &path)?;
        if let Some(stat) = optional(&path)? {
            validate_sidecar(&path, &stat)?;
        }
    }
    Ok(())
}

fn validate_sidecar(path: &Path, stat: &Metadata) -> io::Result<()> {
    validate_removable(path, stat, Metadata::is_file)
}

fn validate_removable(path: &Path, stat: &Metadata, kind: fn(&Metadata) -> bool) -> io::Result<()> {
    // During SQLite close or an owner's exit, lstat can still find the
    // just-unlinked inode. Recheck the name once. A replacement needs the
    // ordinary one-link proof.
    let private = |m: &Metadata, links| kind(m) && m.nlink() == links && private(m, 0o600);
    let detached = |m: &Metadata| private(m, 0);
    if !detached(stat) {
        return check(private(stat, 1), path);
    }
    let Some(now) = optional(path)? else {
        return Ok(());
    };
    if detached(&now) && (stat.dev(), stat.ino()) == (now.dev(), now.ino()) {
        return Ok(());
    }
    check(private(&now, 1), path)
}

// Check the reverse direction too: even a dangling live link could become
// a live database when initialization creates its target. Never follow it.
fn reject_live_aliases(common: &Path) -> io::Result<()> {
    let live = layout::StorePaths::of(common);
    let Some(stat) = optional(&live.dir)? else {
        return Ok(());
    };
    check(stat.is_dir(), &live.dir)?;
    for kind in StoreKind::ALL {
        for suffix in std::iter::once("").chain(SIDECARS) {
            let path = live.dir.join(format!("{}{suffix}", kind.file_name()));
            if let Some(stat) = optional(&path)? {
                check(stat.is_file() && stat.nlink() == 1, &path)?;
            }
        }
    }
    Ok(())
}

fn create(path: &Path) -> io::Result<fs::File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

fn optional(path: &Path) -> io::Result<Option<Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(stat) => Ok(Some(stat)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn owner(stat: &Metadata) -> bool {
    stat.uid() == geteuid().as_raw()
}

fn private(stat: &Metadata, mode: u32) -> bool {
    owner(stat) && stat.mode() & 0o7777 == mode
}

fn private_dir(path: &Path) -> io::Result<Metadata> {
    let stat = git::directory(path, Namespace::Development)?;
    check(private(&stat, 0o700), path)?;
    Ok(stat)
}

fn regular(stat: &Metadata) -> bool {
    stat.is_file() && stat.nlink() == 1 && owner(stat)
}

fn private_file(path: &Path) -> io::Result<Metadata> {
    let stat = fs::symlink_metadata(path)?;
    check(regular(&stat) && private(&stat, 0o600), path)?;
    Ok(stat)
}

/// Git replaces a file by rename. A look just then can still find the inode
/// that lost its name, with no link (032-1440). So look at the name again. Every
/// rule judges the one look that is taken, also the last one.
fn proven(
    path: &Path,
    safe: impl Fn(&Metadata) -> bool,
    mut look: impl FnMut(&Path) -> io::Result<Metadata>,
) -> io::Result<()> {
    let mut stat = look(path)?;
    for again in 1..50 {
        if stat.nlink() != 0 {
            break;
        }
        // Whoever renames may lose the processor in between: then no look finds
        // a link until it runs again. So not more than 47 ms of pauses.
        if again > 2 {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        stat = look(path)?;
    }
    check(regular(&stat) && safe(&stat), path)
}

fn text(path: &Path, limit: u64, safe: impl Fn(&Metadata) -> bool) -> io::Result<String> {
    proven(path, safe, |path| fs::symlink_metadata(path))?;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let mut value = String::new();
    file.take(limit + 1).read_to_string(&mut value)?;
    check(value.len() as u64 <= limit, path)?;
    Ok(value)
}

fn check(ok: bool, path: &Path) -> io::Result<()> {
    if ok { Ok(()) } else { Err(invalid(path)) }
}

fn invalid(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("unsafe clone layout: {}", path.display()),
    )
}

/// Git writes `HEAD.lock` and renames it over `HEAD` (032-1440).
#[test]
fn a_file_that_git_replaces_at_that_moment_is_no_unsafe_layout() {
    use std::{
        sync::atomic::{AtomicBool, Ordering},
        time::{Duration, Instant},
    };
    let tmp = tempfile::tempdir().unwrap();
    let (head, lock) = (tmp.path().join("HEAD"), tmp.path().join("HEAD.lock"));
    let replace = |text: &str| {
        fs::write(&lock, text).unwrap();
        fs::rename(&lock, &head).unwrap();
    };
    replace("ref: refs/heads/a\n");
    let done = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            let end = Instant::now() + Duration::from_secs(1);
            while !done.load(Ordering::Relaxed) && Instant::now() < end {
                replace("ref: refs/heads/a\n");
                replace("ref: refs/heads/b\n");
            }
            done.store(true, Ordering::Relaxed);
        });
        let mut looks = 0;
        let bad = loop {
            if looks == 100_000 || done.load(Ordering::Relaxed) {
                break None;
            }
            looks += 1;
            match git::line(&head, Namespace::Live) {
                Ok(line) if line.starts_with("ref: refs/heads/") => (),
                other => break Some(other),
            }
        };
        done.store(true, Ordering::Relaxed);
        assert!(bad.is_none(), "look {looks}: {bad:?}");
        assert!(looks > 100, "{looks}");
    });
}

#[test]
fn what_stands_there_after_a_look_without_a_link_meets_every_rule() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("HEAD");
    // Pin the inode, so that no look depends on timing.
    let held = create(&path).unwrap();
    fs::remove_file(&path).unwrap();
    let gone = held.metadata().unwrap();
    assert_eq!(gone.nlink(), 0);
    // The first two looks find no link, then what is at the path.
    let after = || {
        let mut looks = 0;
        proven(
            &path,
            |m| Namespace::Live.safe_mode(m),
            |path| {
                looks += 1;
                match looks {
                    1 | 2 => Ok(gone.clone()),
                    _ => fs::symlink_metadata(path),
                }
            },
        )
    };
    let refused = |now: io::Result<()>| now.unwrap_err().kind() == io::ErrorKind::InvalidData;
    assert_eq!(after().unwrap_err().kind(), io::ErrorKind::NotFound);
    let file = create(&path).unwrap();
    after().unwrap();
    file.set_permissions(fs::Permissions::from_mode(0o602))
        .unwrap();
    assert!(refused(after()));
    file.set_permissions(fs::Permissions::from_mode(0o600))
        .unwrap();
    fs::hard_link(&path, tmp.path().join("second")).unwrap();
    assert!(refused(after()));
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(tmp.path().join("second"), &path).unwrap();
    assert!(refused(after()));

    let mut looks = 0;
    let never = proven(
        &path,
        |_| true,
        |_| {
            looks += 1;
            Ok(gone.clone())
        },
    );
    assert!(refused(never) && looks == 50, "{looks}");
}

#[test]
fn unlinked_sidecar_is_absent_but_its_replacement_must_be_safe() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("store.sqlite-wal");
    // Pin the inode so the zero-link sample does not depend on unlink timing.
    let held = create(&path).unwrap();
    fs::remove_file(&path).unwrap();
    let gone = held.metadata().unwrap();
    assert_eq!(gone.nlink(), 0);
    assert!(!regular(&gone));
    validate_sidecar(&path, &gone).unwrap();

    let other = tmp.path().join("other");
    create(&other).unwrap();
    symlink(&other, &path).unwrap();
    assert!(validate_sidecar(&path, &gone).is_err());
    fs::remove_file(&path).unwrap();
    fs::hard_link(&other, &path).unwrap();
    assert!(validate_sidecar(&path, &gone).is_err());
    fs::remove_file(&other).unwrap();
    validate_sidecar(&path, &gone).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    assert!(validate_sidecar(&path, &gone).is_err());
    held.set_permissions(fs::Permissions::from_mode(0o640))
        .unwrap();
    fs::remove_file(&path).unwrap();
    assert!(validate_sidecar(&path, &held.metadata().unwrap()).is_err());
}
