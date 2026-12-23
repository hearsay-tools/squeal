//! The pool's directory as `#prepareDir` makes it (`preparePrivateDir`, `src/core/daemon/paths.ts`):
//! created private when missing, a mode-only fault repaired as `repairablePrivateDir` allows,
//! and refused unless it is this uid's directory with no group or other bits.

use std::fs::{self, DirBuilder, File, Permissions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use super::PoolError;

const ROLE: &str = "capacity pool directory";

/// A pool directory checked private at [`PoolDir::prepare`]. TypeScript checks it on each
/// acquire; a caller prepares it again before each look that takes permits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolDir {
    path: PathBuf,
}

impl PoolDir {
    /// `preparePrivateDir(dir, uid, "capacity pool directory")`, with `dir` an absolute path
    /// (`slowSlotDir`). Its parent is made (`recursive`, mode 0700) and then resolved to its real
    /// path, since permits open with `SQLITE_OPEN_NOFOLLOW`, which refuses a link anywhere in the
    /// path; the pool's own name is never resolved. The directory is checked through one
    /// `O_DIRECTORY | O_NOFOLLOW` descriptor, so a link in its place is refused as TypeScript's
    /// `lstat` refuses it, and the repair (`fchmod`) cannot reach another file.
    pub fn prepare(dir: &Path, uid: u32) -> Result<PoolDir, PoolError> {
        let io = |path: &Path| {
            let path = path.to_path_buf();
            move |error| PoolError::Io { path, error }
        };
        let (Some(parent), Some(name)) = (dir.parent(), dir.file_name()) else {
            return Err(PoolError::Refused(format!(
                "{ROLE} {} is not a directory; refusing to use it",
                dir.display()
            )));
        };
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(parent)
            .map_err(io(parent))?;
        let path = fs::canonicalize(parent).map_err(io(parent))?.join(name);
        let created = match DirBuilder::new().mode(0o700).create(&path) {
            Ok(()) => true,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => false,
            Err(e) => return Err(io(&path)(e)),
        };
        let not_dir = || {
            PoolError::Refused(format!(
                "{ROLE} {} is not a directory; refusing to use it",
                path.display()
            ))
        };
        let handle = match File::options()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(&path)
        {
            Ok(handle) => handle,
            Err(e) if matches!(e.raw_os_error(), Some(libc::ELOOP | libc::ENOTDIR)) => {
                return Err(not_dir());
            }
            Err(e) => return Err(io(&path)(e)),
        };
        let stat = handle.metadata().map_err(io(&path))?;
        // The umask may have taken bits off a new directory; the mode must be exactly 0700.
        if (created && stat.uid() == uid) || repairable(&stat, uid, gid()) {
            handle
                .set_permissions(Permissions::from_mode(0o700))
                .map_err(io(&path))?;
        }
        let stat = handle.metadata().map_err(io(&path))?;
        if !stat.is_dir() {
            return Err(not_dir());
        }
        if stat.uid() != uid {
            return Err(PoolError::Refused(format!(
                "{ROLE} {} is owned by uid {}, not {uid}; refusing to use it",
                path.display(),
                stat.uid()
            )));
        }
        if stat.mode() & 0o077 != 0 {
            return Err(PoolError::Refused(format!(
                "{ROLE} {} has mode {:03o}, not 700; refusing to use it",
                path.display(),
                stat.mode() & 0o777
            )));
        }
        Ok(PoolDir { path })
    }

    /// The directory, its parent's real path joined with its own name.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// `repairablePrivateDir`: a directory of `uid` refused for its mode alone, that no other user
/// could have written in. World-writable is refused; group-writable only when its group is the
/// user's primary group.
fn repairable(stat: &fs::Metadata, uid: u32, gid: u32) -> bool {
    if !stat.is_dir() || stat.uid() != uid {
        return false;
    }
    let mode = stat.mode() & 0o777;
    if mode & 0o077 == 0 || mode & 0o002 != 0 {
        return false;
    }
    mode & 0o020 == 0 || stat.gid() == gid
}

/// `process.getgid()` (`currentGid`).
#[allow(unsafe_code)] // One libc call without arguments.
fn gid() -> u32 {
    // SAFETY: `getgid` takes nothing, always succeeds and touches no memory.
    unsafe { libc::getgid() }
}
