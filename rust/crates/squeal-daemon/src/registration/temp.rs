//! Only clean an exclusively created directory through its original descriptor.
use rustix::fs::{
    AtFlags, Dir, FileType, Mode, OFlags, fchmod, fstat, open, openat, statat, unlinkat,
};
use std::{
    ffi::OsStr,
    fs, io,
    os::{
        fd::OwnedFd,
        unix::fs::{DirBuilderExt, MetadataExt},
    },
    path::{Path, PathBuf},
};

/// The most entries that one cleanup removes.
pub(crate) const LIMIT: usize = 8192;

const DIR: OFlags = OFlags::RDONLY
    .union(OFlags::CLOEXEC)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::DIRECTORY);

pub(super) fn validate(parent: &Path) -> io::Result<()> {
    let meta = parent.symlink_metadata()?;
    if !(meta.is_dir()
        && meta.mode() & 0o7777 == 0o700
        && meta.uid() == rustix::process::geteuid().as_raw()
        && parent.canonicalize()? == parent)
    {
        return Err(io::Error::other(
            "need canonical private registration temp parent",
        ));
    }
    Ok(())
}

pub(super) struct Temp {
    pub path: PathBuf,
    pub incarnation: String,
    dir: OwnedFd,
}
impl Temp {
    pub fn create(parent: &Path) -> io::Result<Self> {
        let incarnation = crate::primitives::random_hex()?;
        validate(parent)?;
        let path = parent.join(format!("registration-{incarnation}"));
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        validate(&path)?;
        let dir = open(&path, DIR, Mode::empty())?;
        Ok(Self {
            path,
            incarnation,
            dir,
        })
    }
    pub fn cleanup(&self) -> io::Result<()> {
        self.clean(&mut LIMIT.clone())
    }
    /// Whatever has its name now.
    pub fn deleted(&self) -> bool {
        fstat(&self.dir).is_ok_and(|own| own.st_nlink == 0)
    }
    fn clean(&self, left: &mut usize) -> io::Result<()> {
        // Deleted under us (032-713). What has its name now is a leftover.
        if self.deleted() {
            return Ok(());
        }
        let original = fstat(&self.dir)?;
        let same = || -> io::Result<()> {
            let current = self.path.symlink_metadata()?;
            if (current.dev(), current.ino()) != (original.st_dev as u64, original.st_ino as u64) {
                return Err(io::Error::other("registration temp replaced"));
            }
            Ok(())
        };
        same()?;
        clear(&self.dir, 16, left)?;
        same()?;
        fs::remove_dir(&self.path)
    }
}

fn clear(dir: &OwnedFd, depth: usize, left: &mut usize) -> io::Result<()> {
    for entry in Dir::read_from(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        if matches!(name.to_bytes(), b"." | b"..") {
            continue;
        }
        if *left == 0 || depth == 0 {
            return Err(io::Error::other("registration cleanup limit"));
        }
        *left -= 1;
        let stat = statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
        if FileType::from_raw_mode(stat.st_mode) == FileType::Directory {
            clear(&openat(dir, name, DIR, Mode::empty())?, depth - 1, left)?;
            unlinkat(dir, name, AtFlags::REMOVEDIR)?;
        } else {
            unlinkat(dir, name, AtFlags::empty())?;
        }
    }
    Ok(())
}

/// Under the clone lifetime guard, BEFORE registration opens, never on a live
/// pool. The caller bounds enumeration and supplies its private clone parent.
pub fn cleanup_abandoned(parent: &Path, name: &OsStr) -> io::Result<()> {
    clean_abandoned(parent, name, &mut LIMIT.clone())
}

/// The same, for at most `left` entries, which it counts down. After an error
/// the rest of the folder is still there. A later call goes on with it.
pub(crate) fn clean_abandoned(parent: &Path, name: &OsStr, left: &mut usize) -> io::Result<()> {
    let incarnation = name
        .to_str()
        .and_then(|n| n.strip_prefix("registration-"))
        .filter(|s| crate::primitives::valid_token(s))
        .ok_or_else(|| io::Error::other("not a registration folder"))?
        .to_owned();
    validate(parent)?;
    let path = parent.join(name);
    // Refuses a link and any other file. From here only this descriptor counts.
    let dir = open(&path, DIR, Mode::empty())?;
    let stat = fstat(&dir)?;
    if stat.st_uid != rustix::process::geteuid().as_raw() {
        return Err(io::Error::other("registration folder of another user"));
    }
    // 032-711: a runner that outlived its daemon makes the folder again, with
    // the mode of its umask. Nobody else can reach it: the parent is private.
    if stat.st_mode & 0o7777 != 0o700 {
        fchmod(&dir, Mode::RWXU)?;
    }
    Temp {
        path,
        incarnation,
        dir,
    }
    .clean(left)
}
