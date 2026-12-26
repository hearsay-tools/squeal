//! Installed lockfiles and dependency segments (`environment.ts`, `dependencies.ts`).
//! The source represents one worktree at one observation, including for the
//! lazy scans made later by [`DependencyKeys::of`]. Nothing reads the host.
mod copied;
mod folders;
mod linked;
mod npm;
mod pnpm;
mod scans;
mod segments;

use crate::digest::hex;
use crate::js::sort_utf16;
use copied::Copied;
pub use copied::FolderFiles;
use linked::{Linked, Place};
use segments::Graph;
pub use segments::{DependencyKeys, PackageImport, RunnerPackages};
use sha2::{Digest, Sha256};
use squeal_json::JsString;
use std::{cell::OnceCell, collections::BTreeMap, io};

const NPM: &str = "node_modules/.package-lock.json";
const PNPM: &str = "node_modules/.pnpm/lock.yaml";
// In Vitest's search order. A format without a graph still keys by its bytes.
pub const LOCKFILES: &[(&str, Option<&str>)] = &[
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

pub type ReadLinked<'a> = dyn FnMut(&str, &dyn InstallSource) -> io::Result<()> + 'a;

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
    /// Calls `read` when `path` is a link that leads out of the worktree, with
    /// the folder it leads to and a source for the paths from the file system's
    /// root. A source that cannot read there leaves such a package out.
    fn linked(&self, _path: &str, _read: &mut ReadLinked<'_>) -> io::Result<()> {
        Ok(())
    }
    /// The [`FolderFiles`] of an installed package, without any `node_modules`
    /// in it. Links count by their target's name. It is asked at every look:
    /// a source with cheap stats reads the files only when one of them moved.
    fn folder(&self, dir: &str) -> io::Result<String> {
        copied::read_folder(
            dir,
            |dir| self.entries(dir),
            |path| self.read(path),
            |path| self.read_link(path),
        )
    }
}

/// One installed fingerprint, optionally with a graph for scoped keys.
pub struct InstalledDependencies<'a> {
    pub fingerprint: String,
    pub patches: String,
    pub note: Option<JsString>,
    places: BTreeMap<String, Place>,
    graph: Option<Box<dyn Graph + 'a>>,
}

#[derive(Clone)]
struct Install<'a> {
    source: &'a dyn InstallSource,
    base: String,
    linked: Linked,
    /// Where `node_modules` is, if that is outside the worktree.
    modules: OnceCell<Option<String>>,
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

/// The lockfile that describes one project's install.
struct Found {
    base: String,
    path: &'static str,
    patches: Option<&'static str>,
    content: Vec<u8>,
}

fn find(source: &dyn InstallSource, project: &str) -> io::Result<Option<Found>> {
    for base in ancestors(project) {
        if let Some(found) = lockfile_in(source, base)? {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

fn lockfile_in(source: &dyn InstallSource, base: &str) -> io::Result<Option<Found>> {
    for &(path, patches) in LOCKFILES {
        if let Some(content) = source.read(&under(base, path))? {
            return Ok(Some(Found {
                base: base.to_owned(),
                path,
                patches,
                content,
            }));
        }
    }
    Ok(None)
}

/// The fingerprints of several projects in one observation. A workspace's
/// projects usually share one install: each still searches for its lockfile,
/// but the same bytes at the same place are parsed and walked only once.
/// Never keep this for a later observation.
#[derive(Default)]
pub struct Fingerprints(Vec<(Found, String)>);

impl Fingerprints {
    /// The `fingerprint` that [`installed_dependencies`] gives this project.
    pub fn of(&mut self, source: &dyn InstallSource, project: &str) -> io::Result<String> {
        let found = find(source, project)?;
        if let Some(f) = &found
            && let Some((_, known)) = self
                .0
                .iter()
                .find(|(k, _)| k.base == f.base && k.path == f.path && k.content == f.content)
        {
            return Ok(known.clone());
        }
        let fingerprint = read_install(source, found.as_ref(), Linked::default())?.fingerprint;
        if let Some(f) = found {
            self.0.push((f, fingerprint.clone()));
        }
        Ok(fingerprint)
    }
}

/// Search the normalized worktree-relative project directory (`""` for
/// the root) and its parents. Never consult another worktree's install.
pub fn installed_dependencies<'a>(
    source: &'a dyn InstallSource,
    project: &str,
) -> io::Result<InstalledDependencies<'a>> {
    read_install(source, find(source, project)?.as_ref(), Linked::default())
}

fn read_install<'a>(
    source: &'a dyn InstallSource,
    found: Option<&Found>,
    linked: Linked,
) -> io::Result<InstalledDependencies<'a>> {
    let Some(Found {
        base,
        path,
        patches,
        content,
    }) = found
    else {
        return Ok(InstalledDependencies {
            fingerprint: "none".into(),
            patches: "none".into(),
            note: None,
            places: BTreeMap::new(),
            graph: None,
        });
    };
    let install = Install {
        source,
        base: base.to_owned(),
        linked,
        modules: OnceCell::new(),
    };
    let (reading, copied) = match *path {
        NPM => npm::read(&install, &String::from_utf8_lossy(content))?,
        PNPM => pnpm::read(&install, &String::from_utf8_lossy(content))?,
        _ => (Reading::Whole, Copied::default()),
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
            let mut note =
                JsString::from(format!("{lock} does not describe the installed packages ("));
            note.push_js(&reason);
            note.push_str(&format!(
                "); dependencies are keyed by their package.json files until {manager} rewrites it"
            ));
            (Some(note), None)
        }
    };
    hash.update(copied.text());
    let mut patch_hash = Sha256::new();
    if let Some(dir) = patches {
        add_patches(source, &install.path(dir), &mut hash, &mut patch_hash)?;
    }
    Ok(InstalledDependencies {
        fingerprint: hex(&hash.finalize()),
        patches: hex(&patch_hash.finalize()),
        note,
        places: copied.places(),
        graph,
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
