//! Installed lockfiles and dependency segments (`environment.ts`, `dependencies.ts`).
//! The source represents one worktree at one observation, including for the
//! lazy scans made later by [`DependencyKeys::of`]. Nothing reads the host.
mod folders;
mod npm;
mod pnpm;
mod scans;
mod segments;

use crate::digest::hex;
use crate::js::sort_utf16;
use segments::Graph;
pub use segments::{DependencyKeys, PackageImport, RunnerPackages};
use sha2::{Digest, Sha256};
use squeal_json::JsString;
use std::io;

const NPM: &str = "node_modules/.package-lock.json";
const PNPM: &str = "node_modules/.pnpm/lock.yaml";
// In Vitest's search order. A format without a graph still keys by its bytes.
const LOCKFILES: &[(&str, Option<&str>)] = &[
    (NPM, Some("patches")),
    ("node_modules/.yarn-state.yml", None),
    (".pnp.cjs", Some(".yarn/patches")),
    (".pnp.js", Some(".yarn/patches")),
    ("node_modules/.yarn-integrity", Some("patches")),
    (PNPM, None),
    (".rush/temp/shrinkwrap-deps.json", None),
    ("bun.lock", Some("patches")),
    ("bun.lockb", Some("patches")),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EntryKind {
    Directory,
    File,
    Link,
    Other,
}

/// Worktree-relative paths with `/` separators. As with Node, distinguish
/// a missing directory from an empty one: an unreadable package is opaque.
pub trait InstallSource {
    /// `None` for absent or not a file. Follows links, like `readIfFile`.
    fn read(&self, path: &str) -> io::Result<Option<Vec<u8>>>;
    /// Follow `dir` itself, but report immediate dirent kinds without
    /// following links on the entries (including npm workspace links).
    fn entries(&self, dir: &str) -> io::Result<Vec<(String, EntryKind)>>;
    /// Identity of a directory after following links (e.g. canonical path),
    /// the same for every alias. `None` for missing or not a directory.
    /// As for `read` and `entries`, reject cycles and worktree escapes.
    fn patch_directory_id(&self, path: &str) -> io::Result<Option<String>>;
    /// `lstat` mtime in milliseconds (`crate::js::stat_ms`), None if missing.
    fn modified(&self, path: &str) -> io::Result<Option<f64>>;
    fn read_link(&self, path: &str) -> io::Result<String>;
}

/// One installed fingerprint, optionally with a graph for scoped keys.
pub struct InstalledDependencies<'a> {
    pub fingerprint: String,
    pub patches: String,
    pub note: Option<JsString>,
    graph: Option<Box<dyn Graph + 'a>>,
}

#[derive(Clone)]
struct Install<'a> {
    source: &'a dyn InstallSource,
    base: String,
}

impl Install<'_> {
    fn path(&self, path: &str) -> String {
        under(&self.base, path)
    }

    fn local<'a>(&self, from: &'a str) -> Option<&'a str> {
        if self.base.is_empty() {
            Some(from)
        } else if from == self.base {
            Some("")
        } else {
            from.strip_prefix(&self.base)?.strip_prefix('/')
        }
    }

    fn mtime(&self, path: &str) -> io::Result<f64> {
        let path = self.path(path);
        self.source
            .modified(&path)?
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, path))
    }
}

fn under(dir: &str, path: &str) -> String {
    if path.is_empty() {
        dir.to_owned()
    } else if dir.is_empty() {
        path.to_owned()
    } else {
        format!("{dir}/{path}")
    }
}

fn ancestors(from: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(from), |dir| {
        (!dir.is_empty()).then(|| dir.rsplit_once('/').map_or("", |(parent, _)| parent))
    })
}

enum Reading<'a> {
    Whole,
    Normalized(String, Option<Box<dyn Graph + 'a>>),
    Stale {
        manager: &'static str,
        reason: JsString,
        folders: String,
    },
}

/// Search the normalized worktree-relative project directory (`""` for
/// the root) and its parents. Never consult another worktree's install.
pub fn installed_dependencies<'a>(
    source: &'a dyn InstallSource,
    project: &str,
) -> io::Result<InstalledDependencies<'a>> {
    for base in ancestors(project) {
        for &(path, patches) in LOCKFILES {
            let Some(content) = source.read(&under(base, path))? else {
                continue;
            };
            let install = Install {
                source,
                base: base.to_owned(),
            };
            let reading = match path {
                NPM => npm::read(&install, &String::from_utf8_lossy(&content))?,
                PNPM => pnpm::read(&install, &String::from_utf8_lossy(&content))?,
                _ => Reading::Whole,
            };
            let mut hash = Sha256::new();
            hash.update(format!("{path}\0"));
            let (note, graph) = match reading {
                Reading::Whole => {
                    hash.update(content);
                    (None, None)
                }
                Reading::Normalized(text, graph) => {
                    hash.update(b"squeal-installed/2\0");
                    hash.update(text);
                    (None, graph)
                }
                Reading::Stale {
                    manager,
                    reason,
                    folders,
                } => {
                    hash.update(format!("stale\0{folders}"));
                    let lock = install.path(path);
                    let mut note = JsString::from(format!(
                        "{lock} does not describe the installed packages ("
                    ));
                    note.push_js(&reason);
                    note.push_str(&format!("); dependencies are keyed by their package.json files until {manager} rewrites it"));
                    (Some(note), None)
                }
            };
            let mut patch_hash = Sha256::new();
            if let Some(dir) = patches {
                add_patches(source, &install.path(dir), &mut hash, &mut patch_hash)?;
            }
            return Ok(InstalledDependencies {
                fingerprint: hex(&hash.finalize()),
                patches: hex(&patch_hash.finalize()),
                note,
                graph,
            });
        }
    }
    Ok(InstalledDependencies {
        fingerprint: "none".into(),
        patches: "none".into(),
        note: None,
        graph: None,
    })
}

fn entries(source: &dyn InstallSource, dir: &str) -> io::Result<Vec<(String, EntryKind)>> {
    match source.entries(dir) {
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(vec![])
        }
        result => result,
    }
}

fn add_patches(
    source: &dyn InstallSource,
    dir: &str,
    hash: &mut Sha256,
    patches: &mut Sha256,
) -> io::Result<()> {
    let mut files = vec![];
    // Node's recursive readdir follows directory links under patches.
    // Keep the logical spelling for reads and hashing. Only a repeated
    // ancestor is a cycle: two sibling aliases both contribute their files.
    let mut stack = vec![(String::new(), 0)];
    let mut ancestors = vec![];
    while let Some((at, depth)) = stack.pop() {
        let full = under(dir, &at);
        let Some(id) = source.patch_directory_id(&full)? else {
            if !at.is_empty() {
                files.push(at); // A file link or a dangling link, read below.
            }
            continue;
        };
        ancestors.truncate(depth);
        if ancestors.contains(&id) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("cycle in patch directories at {full}"),
            ));
        }
        ancestors.push(id);
        for (name, kind) in entries(source, &full)? {
            let path = under(&at, &name);
            if matches!(kind, EntryKind::Directory | EntryKind::Link) {
                stack.push((path, depth + 1));
            } else {
                files.push(path);
            }
        }
    }
    sort_utf16(&mut files);
    for path in files {
        if let Some(bytes) = source.read(&under(dir, &path))? {
            let header = format!("\0{path}\0{}\0", bytes.len());
            for target in [&mut *hash, &mut *patches] {
                target.update(&header);
                target.update(&bytes);
            }
        }
    }
    Ok(())
}
