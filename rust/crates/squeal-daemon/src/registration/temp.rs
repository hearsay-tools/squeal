//! Only clean an exclusively created directory through its original descriptor.
use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, fstat, open, openat, statat, unlinkat};
use std::{
    ffi::OsStr,
    fs::{self, File},
    io::{self, Read},
    os::{
        fd::OwnedFd,
        unix::fs::{DirBuilderExt, MetadataExt},
    },
    path::{Path, PathBuf},
};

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
        let mut bytes = [0; 16];
        File::open("/dev/urandom")?.read_exact(&mut bytes)?;
        let incarnation = format!("{:032x}", u128::from_be_bytes(bytes));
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
        let original = fstat(&self.dir)?;
        let same = || -> io::Result<()> {
            let current = self.path.symlink_metadata()?;
            if (current.dev(), current.ino()) != (original.st_dev as u64, original.st_ino as u64) {
                return Err(io::Error::other("registration temp replaced"));
            }
            Ok(())
        };
        same()?;
        clear(&self.dir, 16, &mut 8192)?;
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
    let incarnation = name
        .to_str()
        .and_then(|n| n.strip_prefix("registration-"))
        .filter(|s| s.len() == 32 && s.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')))
        .ok_or(io::ErrorKind::InvalidInput)?;
    validate(parent)?;
    let path = parent.join(name);
    validate(&path)?;
    let dir = open(&path, DIR, Mode::empty())?;
    Temp {
        path,
        dir,
        incarnation: incarnation.to_owned(),
    }
    .cleanup()
}
