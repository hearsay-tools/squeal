//! Runner graph and reporter filenames are tier-local, not worktree-local.
use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, fstat, open, openat, statat, unlinkat};
use std::{
    fs::{DirBuilder, File},
    io::{self, Read},
    os::{fd::OwnedFd, unix::fs::DirBuilderExt},
    path::{Path, PathBuf},
};

const DIR: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

pub(super) struct RunLogs {
    pub path: PathBuf,
    dir: OwnedFd,
}

impl RunLogs {
    pub fn create(temp: &Path) -> io::Result<Self> {
        // Never derive a path from the caller's run id. Even a restarted engine
        // must not reopen an earlier tier's directory or race a late child.
        let mut random = [0; 16];
        File::open("/dev/urandom")?.read_exact(&mut random)?;
        let path = temp.join(format!("run-{:032x}", u128::from_ne_bytes(random)));
        DirBuilder::new().mode(0o700).create(&path)?;
        let dir = open(&path, DIR, Mode::empty())?;
        Ok(Self { path, dir })
    }

    pub fn cleanup(self) -> io::Result<()> {
        // Only walk the original descriptor. Never follow a runner-created link
        // or recursively delete the shared registration temp.
        let own = fstat(&self.dir)?;
        let mut budget = 8192;
        clear(&self.dir, 16, &mut budget)?;
        let current = self.path.symlink_metadata()?;
        use std::os::unix::fs::MetadataExt;
        if (own.st_dev as u64, own.st_ino as u64) != (current.dev(), current.ino()) {
            return Err(io::Error::other("run directory replaced"));
        }
        std::fs::remove_dir(self.path)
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
            return Err(io::Error::other("run log cleanup limit"));
        }
        *left -= 1;
        let mode = statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?.st_mode;
        if FileType::from_raw_mode(mode) == FileType::Directory {
            let child = openat(dir, name, DIR, Mode::empty())?;
            clear(&child, depth - 1, left)?;
            unlinkat(dir, name, AtFlags::REMOVEDIR)?;
        } else {
            unlinkat(dir, name, AtFlags::empty())?;
        }
    }
    Ok(())
}
