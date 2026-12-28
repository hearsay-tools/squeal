//! Worktree manifests, incremental sync and the remote tree host.
pub mod git;
pub mod host;
mod install;
pub mod lock;
pub mod owner;
mod process;
mod record;
mod runs;
mod sweep;
use crate::{
    blob_cache::RACY_WINDOW_MS,
    tree_wire::{TreeEntry, TreeMode, TreeWrite, inside_root, pack_files, tree_blob},
};
pub use git::{tree_members, tree_paths, tree_paths_for, tree_pathspecs};
use squeal_json::JsString;
use squeal_keys::js::stat_ms;
use squeal_worktree::WorktreeEnv;
use std::{
    collections::{BTreeSet, HashSet},
    fs,
    io::{self, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
    time::SystemTime,
};

pub const WRITE_BYTES: usize = 8 * 1024 * 1024;

fn mode(info: &fs::Metadata) -> Option<TreeMode> {
    if info.is_symlink() {
        Some(TreeMode::Link)
    } else if !info.is_file() {
        None
    } else if info.mode() & 0o111 != 0 {
        Some(TreeMode::Executable)
    } else {
        Some(TreeMode::Plain)
    }
}

/// The wire hashes a link's UTF-8 target, never the contents of its referent.
pub fn read_entry(root: &Path, path: &JsString) -> Option<(TreeEntry, Vec<u8>)> {
    let at = root.join(path.as_str().filter(|s| inside_root(s))?);
    let mode = mode(&at.symlink_metadata().ok()?)?;
    let bytes = if mode == TreeMode::Link {
        fs::read_link(at)
            .ok()?
            .to_string_lossy()
            .as_bytes()
            .to_vec()
    } else {
        let mut f = fs::File::options()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
            .open(at)
            .ok()?;
        if !f.metadata().ok()?.is_file() {
            return None;
        }
        let mut buf = vec![];
        f.read_to_end(&mut buf).ok()?;
        buf
    };
    Some((
        TreeEntry {
            path: path.clone(),
            blob: tree_blob(&bytes).into(),
            mode,
        },
        bytes,
    ))
}

fn unchanged(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    a.ino() == b.ino()
        && a.dev() == b.dev()
        && a.len() == b.len()
        && a.mode() == b.mode()
        && a.mtime() == b.mtime()
        && a.mtime_nsec() == b.mtime_nsec()
        && a.ctime() == b.ctime()
        && a.ctime_nsec() == b.ctime_nsec()
}

/// The guest's inputs, keyed by the worktree's blob format, not the wire's.
pub type Blobs = std::collections::HashMap<String, (String, TreeMode)>;

#[derive(Default)]
pub(crate) struct Manifest {
    pub blobs: Blobs,
    sha256: bool,
}
impl Manifest {
    // Both the original tree and the writes that replace parts of it call
    // this with the bytes they read. Only SHA-1 can reuse an index entry.
    fn record(&mut self, entry: &TreeEntry, bytes: &[u8]) {
        use squeal_keys::files::{ObjectFormat, blob_hash};
        if self.sha256 {
            let blob = blob_hash(bytes, ObjectFormat::Sha256);
            self.blobs
                .insert(entry.path.as_str().unwrap().into(), (blob, entry.mode));
        } else {
            self.wire(entry);
        }
    }
    fn wire(&mut self, entry: &TreeEntry) {
        self.blobs.insert(
            entry.path.as_str().unwrap().into(),
            (entry.blob.as_str().unwrap().into(), entry.mode),
        );
    }
}

/// Reuse clean SHA-1 index ids only with two matching, non-racy stats.
/// The file type and executable bits always come from disk, even when Git
/// is configured to ignore them.
pub fn tree_entries(env: &WorktreeEnv) -> io::Result<Vec<TreeEntry>> {
    export_entries(env, None)
}

pub(crate) fn export_entries(
    env: &WorktreeEnv,
    mut manifest: Option<&mut Manifest>,
) -> io::Result<Vec<TreeEntry>> {
    let paths = tree_paths(env)?;
    if paths.is_empty() {
        return Ok(vec![]);
    }
    let format = process::run(env, &["rev-parse", "--show-object-format"], &[]);
    let format = format.as_ref().map(|s| s.trim_ascii()).unwrap_or_default();
    if format != b"sha1" {
        if let Some(m) = manifest.as_mut() {
            m.sha256 = format == b"sha256";
        }
        return Ok(paths
            .iter()
            .filter_map(|path| {
                let (entry, bytes) = read_entry(env.root(), path)?;
                if let Some(m) = manifest.as_mut() {
                    m.record(&entry, &bytes);
                }
                Some(entry)
            })
            .collect());
    }
    let start = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as f64;
    let stat = |p: &JsString| env.root().join(p.as_str()?).symlink_metadata().ok();
    let before: Vec<_> = paths.iter().map(stat).collect();
    let clean = git::clean_index(env)?;
    let reuse = |p: &JsString, before: Option<fs::Metadata>| {
        let c = clean.get(p.as_str()?.as_bytes())?;
        let after = stat(p)?;
        if c.link != after.is_symlink()
            || !unchanged(&before?, &after)
            || start - stat_ms(after.mtime(), after.mtime_nsec()) < RACY_WINDOW_MS
        {
            return None;
        }
        Some(TreeEntry {
            path: p.clone(),
            mode: mode(&after)?,
            blob: c.oid.clone(),
        })
    };
    Ok(paths
        .iter()
        .zip(before)
        .filter_map(|(p, b)| {
            let entry = reuse(p, b).or_else(|| read_entry(env.root(), p).map(|r| r.0))?;
            if let Some(m) = manifest.as_mut() {
                m.wire(&entry);
            }
            Some(entry)
        })
        .collect())
}

/// Split on uncompressed bytes. A file larger than the limit travels alone.
pub fn writes_for(
    root: &Path,
    paths: &[JsString],
    tree: &[JsString],
    limit: usize,
) -> Vec<TreeWrite> {
    export_writes(root, paths, tree, limit, None)
}

pub(crate) fn export_writes(
    root: &Path,
    paths: &[JsString],
    tree: &[JsString],
    limit: usize,
    mut manifest: Option<&mut Manifest>,
) -> Vec<TreeWrite> {
    let members: HashSet<_> = tree.iter().collect();
    let mut writes = vec![];
    let mut files = vec![];
    let mut removed = vec![];
    let mut size = 0;
    let mut flush = |files: &mut Vec<_>, removed: &mut Vec<_>| {
        if !files.is_empty() || !removed.is_empty() {
            writes.push(TreeWrite {
                removed: std::mem::take(removed),
                ..pack_files(files)
            });
            files.clear();
        }
    };
    for path in paths.iter().collect::<BTreeSet<_>>() {
        // Only the syntax check needs UTF-8. Preserve the original UTF-16
        // even for a removal that cannot represent a local filename.
        if !inside_root(path.to_string_lossy().as_bytes()) {
            continue;
        }
        let Some(read) = members
            .contains(path)
            .then(|| read_entry(root, path))
            .flatten()
        else {
            if let (Some(m), Some(name)) = (manifest.as_mut(), path.as_str()) {
                m.blobs.remove(name);
            }
            removed.push(path.clone());
            continue;
        };
        if size > 0 && size + read.1.len() > limit {
            flush(&mut files, &mut removed);
            size = 0;
        }
        if let Some(m) = manifest.as_mut() {
            m.record(&read.0, &read.1);
        }
        size += read.1.len();
        files.push(read);
    }
    flush(&mut files, &mut removed);
    writes
}
