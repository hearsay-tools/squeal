//! Read-only install adapter for the key crate. Never follow a patch tree outside this checkout.
use squeal_keys::{
    js::stat_ms,
    packages::{EntryKind, InstallSource, ReadLinked},
};
use std::{
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};
pub struct Disk<'a> {
    root: &'a Path,
    /// The checkout, also for a source that reads from the root of the disk.
    checkout: &'a Path,
}
impl<'a> Disk<'a> {
    pub fn new(checkout: &'a Path) -> Self {
        Self {
            root: checkout,
            checkout,
        }
    }
    fn resolve(&self, p: &str) -> io::Result<Option<PathBuf>> {
        match self.root.join(p).canonicalize() {
            Ok(path) if path.starts_with(self.root) => Ok(Some(path)),
            Ok(_) => Err(io::Error::other(format!("install escapes worktree: {p}"))),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }
}
impl InstallSource for Disk<'_> {
    fn read(&self, p: &str) -> io::Result<Option<Vec<u8>>> {
        self.resolve(p)?
            .filter(|s| s.is_file())
            .map(fs::read)
            .transpose()
    }
    fn entries(&self, p: &str) -> io::Result<Vec<(String, EntryKind)>> {
        let Some(d) = self.resolve(p)? else {
            return Ok(vec![]);
        };
        fs::read_dir(d)?
            .map(|e| {
                let e = e?;
                let k = e.file_type()?;
                Ok((
                    e.file_name().to_string_lossy().into_owned(),
                    if k.is_dir() {
                        EntryKind::Directory
                    } else if k.is_file() {
                        EntryKind::File
                    } else if k.is_symlink() {
                        EntryKind::Link
                    } else {
                        EntryKind::Other
                    },
                ))
            })
            .collect()
    }
    fn patch_directory_id(&self, p: &str) -> io::Result<Option<String>> {
        Ok(self
            .resolve(p)?
            .filter(|s| s.is_dir())
            .map(|s| s.display().to_string()))
    }
    fn modified(&self, p: &str) -> io::Result<Option<f64>> {
        match fs::symlink_metadata(self.root.join(p)) {
            Ok(m) => Ok(Some(stat_ms(m.mtime(), m.mtime_nsec()))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn read_link(&self, p: &str) -> io::Result<String> {
        Ok(fs::read_link(self.root.join(p))?.display().to_string())
    }
    fn linked(&self, p: &str, read: &mut ReadLinked<'_>) -> io::Result<()> {
        let real = match self.root.join(p).canonicalize() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            real => real?,
        };
        if real.starts_with(self.checkout) {
            return Ok(());
        }
        let dir = real.to_str().ok_or(io::ErrorKind::InvalidData)?;
        let outside = Self {
            root: Path::new("/"),
            checkout: self.checkout,
        };
        read(dir.trim_start_matches('/'), &outside)
    }
}
