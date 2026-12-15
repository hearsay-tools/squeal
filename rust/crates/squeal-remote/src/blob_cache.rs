//! Stat-cached local proofs and dependency fingerprints for remote lanes.
mod installed;
use crate::tree_wire::{inside_root, tree_blob};
pub use installed::{InstalledFingerprintCache, installed_fingerprint, touches_installed};
use squeal_keys::js::stat_ms;
use std::{
    collections::HashMap,
    ffi::OsStr,
    fs::{self, Metadata},
    io::{self, Read},
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    time::SystemTime,
};

pub const RACY_WINDOW_MS: f64 = 2000.;
const MAX_ENTRIES: usize = 50_000;
fn now() -> f64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as f64
}

#[derive(Clone, Debug, PartialEq)]
struct Stat {
    ino: u64,
    dev: u64,
    size: u64,
    mode: u32,
    mtime: f64,
    ctime: f64,
}
impl From<&Metadata> for Stat {
    fn from(m: &Metadata) -> Self {
        Self {
            ino: m.ino(),
            dev: m.dev(),
            size: m.len(),
            mode: m.mode(),
            mtime: stat_ms(m.mtime(), m.mtime_nsec()),
            ctime: stat_ms(m.ctime(), m.ctime_nsec()),
        }
    }
}

fn read_regular(path: &Path) -> io::Result<Vec<u8>> {
    let mut file = fs::File::options()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other(format!(
            "{} is not a regular file",
            path.display()
        )));
    }
    let mut bytes = vec![];
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}
struct Cached {
    stat: Stat,
    hashed_at: f64,
    blob: String,
}
pub struct BlobCache {
    root: PathBuf,
    entries: HashMap<Vec<u8>, Cached>,
}
impl BlobCache {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.into(),
            entries: HashMap::new(),
        }
    }
    pub fn blobs(&mut self, paths: &[impl AsRef<[u8]>]) -> HashMap<Vec<u8>, Option<String>> {
        let mut result = HashMap::new();
        for path in paths {
            let path = path.as_ref();
            result
                .entry(path.to_vec())
                .or_insert_with(|| self.blob_at(path, now()));
        }
        result
    }
    pub fn blob_at(&mut self, path: &[u8], at: f64) -> Option<String> {
        if !inside_root(path) {
            return None;
        }
        let full = self.root.join(OsStr::from_bytes(path));
        let old = self.entries.remove(path);
        let meta = fs::symlink_metadata(&full).ok()?;
        if meta.is_symlink() {
            // readlink(..., 'utf8') encodes replacement characters in a link target.
            return Some(tree_blob(
                fs::read_link(full).ok()?.to_string_lossy().as_bytes(),
            ));
        }
        if !meta.is_file() {
            return None;
        }
        let stat = Stat::from(&meta);
        let cached = match old {
            Some(hit) if stat == hit.stat && hit.hashed_at - stat.mtime >= RACY_WINDOW_MS => hit,
            _ => Cached {
                stat,
                hashed_at: at,
                blob: tree_blob(&read_regular(&full).ok()?),
            },
        };
        if self.entries.len() >= MAX_ENTRIES {
            self.clear()
        }
        let blob = cached.blob.clone();
        self.entries.insert(path.to_owned(), cached);
        Some(blob)
    }
    pub fn evict(&mut self, paths: &[impl AsRef<[u8]>]) {
        for p in paths {
            self.entries.remove(p.as_ref());
        }
    }
    pub fn clear(&mut self) {
        self.entries.clear()
    }
}
