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
        let all: io::Result<Vec<_>> = fs::read_dir(d)?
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
            .collect();
        // As the engine does, which leaves each log of a linked folder out.
        let log = |(name, kind): &(String, _)| *kind == EntryKind::File && name.ends_with(".log");
        let outside = self.root != self.checkout;
        Ok((all?.into_iter()).filter(|e| !outside || !log(e)).collect())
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_log_counts_in_the_checkout_and_not_in_a_folder_outside_it() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let (app, dep) = (home.join("app"), home.join("dep"));
        for at in [&app, &dep] {
            fs::create_dir(at).unwrap();
            fs::write(at.join("index.js"), "").unwrap();
            fs::write(at.join("run.log"), "").unwrap();
        }
        std::os::unix::fs::symlink(&dep, app.join("linked")).unwrap();
        let names = |source: &dyn InstallSource, p: &str| {
            let mut names: Vec<_> = (source.entries(p).unwrap().into_iter())
                .map(|e| e.0)
                .collect();
            names.sort();
            names
        };
        let disk = Disk::new(&app);
        assert_eq!(names(&disk, ""), ["index.js", "linked", "run.log"]);
        let mut seen = None;
        let mut read = |p: &str, outside: &dyn InstallSource| {
            seen = Some(names(outside, p));
            Ok(())
        };
        disk.linked("linked", &mut read).unwrap();
        assert_eq!(seen.unwrap(), ["index.js"]);
    }
}
