//! The `/proc` directory one source reads, under the root it was given: the one place this
//! crate, and `squeal-presence` through it, names `/proc`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// `join(root, "proc")`, and the reads `proc.ts` makes under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcRoot {
    proc: PathBuf,
}

impl ProcRoot {
    /// `/proc` under `root`: `/` but in tests.
    pub fn new(root: &Path) -> Self {
        Self {
            proc: root.join("proc"),
        }
    }

    /// The machine's own `/proc`.
    pub fn host() -> Self {
        Self::new(Path::new("/"))
    }

    /// The path of `relative` under `/proc`.
    pub fn path(&self, relative: &str) -> PathBuf {
        self.proc.join(relative)
    }

    /// `readFileSync(path)`: the bytes, or why they cannot be read.
    pub fn bytes(&self, relative: &str) -> io::Result<Vec<u8>> {
        fs::read(self.path(relative))
    }

    /// `readFileSync(path, "utf8")`, `None` on any failure: invalid bytes become U+FFFD as
    /// Node's decoder makes them (maximal subparts, as `from_utf8_lossy`).
    pub fn text(&self, relative: &str) -> Option<String> {
        let bytes = self.bytes(relative).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// `readlinkSync(path)`, decoded as `utf8`; `None` on any failure.
    pub fn link(&self, relative: &str) -> Option<String> {
        let target = fs::read_link(self.path(relative)).ok()?;
        Some(target.to_string_lossy().into_owned())
    }

    /// `readdirSync(path)`'s names as raw bytes, in libuv's order (`scandir` sorted by
    /// `strcmp`); `None` on any failure.
    pub fn names(&self, relative: &str) -> Option<Vec<Vec<u8>>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(self.path(relative)).ok()? {
            names.push(name_bytes(&entry.ok()?.file_name()));
        }
        names.sort();
        Some(names)
    }

    /// `statSync(path).uid`; `None` on any failure.
    pub fn uid(&self, relative: &str) -> Option<f64> {
        uid_of(&fs::metadata(self.path(relative)).ok()?)
    }

    /// `pidNamespace`: the link `self/ns/pid` names, `pid:[4026531836]`.
    pub fn pid_namespace(&self) -> Option<String> {
        self.link("self/ns/pid")
    }
}

#[cfg(unix)]
fn name_bytes(name: &std::ffi::OsStr) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    name.as_bytes().to_vec()
}

#[cfg(not(unix))]
fn name_bytes(name: &std::ffi::OsStr) -> Vec<u8> {
    name.to_string_lossy().into_owned().into_bytes()
}

#[cfg(unix)]
fn uid_of(meta: &fs::Metadata) -> Option<f64> {
    use std::os::unix::fs::MetadataExt;
    Some(f64::from(meta.uid()))
}

#[cfg(not(unix))]
fn uid_of(_meta: &fs::Metadata) -> Option<f64> {
    None
}
