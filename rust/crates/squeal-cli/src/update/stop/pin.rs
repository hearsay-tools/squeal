//! 032-1224: the store directory of a clone, held open from before the last
//! census to the end of the switch. While the switch waits for one daemon,
//! another clone can be renamed, deleted or replaced. Its path then names
//! nothing or something else, and its store was never flushed.
use super::super::{Result, active::absent};
use std::{
    fs, io,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

pub(super) struct Pin {
    /// The clone's common directory, as the census names it.
    common: PathBuf,
    dir: fs::File,
}

fn id(m: &fs::Metadata) -> (u64, u64) {
    (m.dev(), m.ino())
}

impl Pin {
    /// None: this clone has no store directory.
    pub(super) fn new(common: &Path) -> Result<Option<Self>> {
        let path = common.join("squeal");
        if absent(&path) {
            return Ok(None);
        }
        let dir = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
            .open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Some(Self {
            common: common.into(),
            dir,
        }))
    }

    /// Whether `path` is this directory.
    pub(super) fn is(&self, path: &Path) -> io::Result<bool> {
        match path.symlink_metadata() {
            Ok(m) => Ok(id(&m) == id(&self.dir.metadata()?)),
            Err(_) if absent(path) => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Refuses unless the clone is where the census found it.
    pub(super) fn check(&self) -> Result<()> {
        let path = self.common.join("squeal");
        let here = self
            .is(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if here {
            return Ok(());
        }
        let now = opened(&self.dir).filter(|now| self.is(now).unwrap_or(false));
        let what = match now.as_deref().and_then(Path::parent) {
            Some(now) => format!(
                "{}: this repository was moved during the switch. It is now at {}.",
                self.common.display(),
                now.display()
            ),
            None => format!(
                "{}: this repository was deleted or moved during the switch.",
                self.common.display()
            ),
        };
        Err(format!("{what} Nothing was switched. Retry in a few seconds.").into())
    }
}

/// The present path of an open directory.
#[cfg(target_os = "linux")]
fn opened(dir: &fs::File) -> Option<PathBuf> {
    use std::os::fd::AsRawFd;
    fs::read_link(format!("/proc/self/fd/{}", dir.as_raw_fd())).ok()
}
#[cfg(target_os = "macos")]
fn opened(dir: &fs::File) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let path = rustix::fs::getpath(dir).ok()?;
    Some(std::ffi::OsString::from_vec(path.into_bytes()).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clone_that_moves_goes_or_is_replaced_is_no_longer_the_pinned_one() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().canonicalize().unwrap();
        let common = home.join("old/.git");
        assert!(Pin::new(&common).unwrap().is_none());
        fs::create_dir_all(common.join("squeal")).unwrap();
        let pin = Pin::new(&common).unwrap().unwrap();
        pin.check().unwrap();
        let refused = || pin.check().unwrap_err().to_string();

        fs::rename(home.join("old"), home.join("new")).unwrap();
        let moved = home.join("new/.git");
        for replaced in [false, true] {
            if replaced {
                fs::create_dir_all(common.join("squeal")).unwrap();
            }
            let text = refused();
            assert!(text.contains(common.to_str().unwrap()), "{text}");
            assert!(
                text.contains(&format!("now at {}.", moved.display())),
                "{text}"
            );
        }
        fs::remove_dir_all(home.join("new")).unwrap();
        let text = refused();
        assert!(text.contains("deleted or moved"), "{text}");
        assert!(text.contains(common.to_str().unwrap()), "{text}");
    }
}
