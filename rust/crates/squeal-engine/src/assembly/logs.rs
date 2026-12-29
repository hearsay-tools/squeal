//! Runner graph and reporter filenames are tier-local, not worktree-local.
mod archive;
pub use archive::RunArchive;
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
    writer: Option<PathBuf>,
}

fn unique(prefix: &str) -> io::Result<String> {
    let mut random = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut random)?;
    Ok(format!("{prefix}-{:032x}", u128::from_ne_bytes(random)))
}

impl RunLogs {
    pub fn create(temp: &Path) -> io::Result<Self> {
        // Never derive a path from the caller's run id. Even a restarted engine
        // must not reopen an earlier tier's directory or race a late child.
        let path = temp.join(unique("run")?);
        DirBuilder::new().mode(0o700).create(&path)?;
        let dir = open(&path, DIR, Mode::empty())?;
        Ok(Self {
            path,
            dir,
            writer: None,
        })
    }

    // A JS process may recursively mkdir its log parents on exit (coverage).
    // Give it an alias, never the public spelling. Keep the link in place
    // through retirement: a dangling link cannot recreate the old target.
    pub fn dispatch(temp: &Path, js: bool) -> io::Result<Self> {
        let mut logs = Self::create(temp)?;
        if js {
            let name = logs.path.file_name().unwrap();
            let alias = temp.join(format!(".writer-{}", name.to_string_lossy()));
            if let Err(e) = std::os::unix::fs::symlink(name, &alias) {
                logs.cleanup()?;
                return Err(e);
            }
            logs.writer = Some(alias);
        }
        Ok(logs)
    }

    pub fn writer(&self) -> &Path {
        self.writer.as_deref().unwrap_or(&self.path)
    }

    /// By somebody else, with the temporary folder of the worktree (032-713).
    fn deleted(&self) -> bool {
        crate::folder::deleted(&self.dir)
    }

    fn verify(&self) -> io::Result<()> {
        let own = fstat(&self.dir)?;
        let current = self.path.symlink_metadata()?;
        use std::os::unix::fs::MetadataExt;
        if (own.st_dev as u64, own.st_ino as u64) != (current.dev(), current.ino()) {
            return Err(io::Error::other("run directory replaced"));
        }
        Ok(())
    }

    pub fn retire(&mut self) -> io::Result<()> {
        if self.deleted() {
            return Ok(());
        }
        self.verify()?;
        let private = self.path.with_file_name(unique(".retiring")?);
        std::fs::rename(&self.path, &private)?;
        self.path = private;
        self.verify()
    }

    pub fn cleanup(self) -> io::Result<()> {
        self.cleanup_within(16, 8192)
    }

    /// Python repeats the whole path of each module below its bytecode.
    pub fn cleanup_with_bytecode(self) -> io::Result<()> {
        self.cleanup_within(128, 1 << 20)
    }

    fn cleanup_within(self, depth: usize, mut entries: usize) -> io::Result<()> {
        if self.deleted() {
            return Ok(());
        }
        // Only walk the original descriptor. Never follow a runner-created link
        // or recursively delete the shared registration temp.
        clear(&self.dir, depth, &mut entries)?;
        self.verify()?;
        if let Some(alias) = self.writer {
            if !alias.symlink_metadata()?.is_symlink() {
                return Err(io::Error::other("run writer link replaced"));
            }
            std::fs::remove_file(alias)?;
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
