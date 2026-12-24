//! 032-526. Which paths a run reported are its own scratch. A name that stood
//! in the worktree at launch, or may have, never is: only the disk, read as the
//! run starts, proves the opposite. See "The run's own scratch" in NOTES.md
//! for what this does not prove.
use super::{Listing, Still, git, inspect::Entry, inspect::Root, path};
use crate::{paths::validate, revision::Ledger};
use rustix::fs::{self, Dir, FileType, Mode};
use squeal_json::Value;
use squeal_store::repos::TestFileRef;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    io,
    os::fd::OwnedFd,
    path::{Path, PathBuf},
    sync::Arc,
};

/// The paths each test file made itself. Nothing had the name at launch. It is
/// no input of the file if nothing has it when the run is judged either.
#[derive(Default)]
pub(crate) struct Scratch {
    pub root: PathBuf,
    /// With the topmost part of each path that was missing at launch: the
    /// directory `tmp` of `tmp/f` must be gone too, or the next run differs.
    pub files: HashMap<TestFileRef, HashMap<String, PathBuf>>,
}

/// True only for what is proved gone. An error is no proof.
pub(crate) fn gone(root: &Path, rel: &Path) -> bool {
    Root::open(root)
        .and_then(|root| root.inspect(rel))
        .is_ok_and(|entry| matches!(entry, Entry::Missing))
}

/// Git's names in the last pass. They never prove absence: git is silent about
/// an empty directory, a pipe or a socket.
pub(super) struct Names {
    /// Tracked and untracked, also a tracked file that is deleted.
    pub members: Arc<git::Membership>,
    /// What git did not look into: ignored entries and nested checkouts.
    pub opaque: BTreeSet<PathBuf>,
}

/// What stood in the worktree when a run was launched.
pub(crate) struct Launch {
    names: Arc<Names>,
    /// Each directory read to its end, with its entries, NUL-terminated.
    /// Any other directory proves nothing about what is in it.
    read: Vec<(PathBuf, Vec<u8>)>,
    /// Names an overlapping run says it wrote.
    shared: BTreeSet<PathBuf>,
    still: Still,
}

/// Bounds of one launch: entries of one directory, entries in all, and depth.
/// What is beyond them stays unread, so nothing in it is scratch.
const ENTRIES: usize = 4096;
const TOTAL: usize = 200_000;
const DEPTH: usize = 64;

/// Two spellings of one file on a caseless disk must not look like two files.
fn fold(path: &Path) -> PathBuf {
    path.to_string_lossy().to_lowercase().into()
}

struct Walk<'a> {
    opaque: &'a BTreeSet<PathBuf>,
    left: usize,
    read: Vec<(PathBuf, Vec<u8>)>,
    still: Still,
}

impl Walk<'_> {
    /// Descend by open parent, never by name, so no link can redirect it.
    fn read(&mut self, rel: PathBuf, dir: OwnedFd, depth: usize) -> io::Result<()> {
        self.still.note(&rel, &dir)?;
        let mut dir = Dir::new(dir)?;
        let mut names = vec![];
        let mut below = vec![];
        let mut count = 0;
        for item in dir.by_ref() {
            let item = item?;
            let name = item.file_name().to_bytes();
            match name {
                b"." | b".." => continue,
                b".git" if depth == 0 => continue,
                // A nested checkout is a boundary, as in every listing.
                b".git" => return Ok(()),
                _ => (),
            }
            count += 1;
            if count > ENTRIES || self.left == 0 {
                return Ok(());
            }
            self.left -= 1;
            names.extend_from_slice(item.file_name().to_bytes_with_nul());
            // No recorder reports a path below node_modules.
            if matches!(item.file_type(), FileType::Directory | FileType::Unknown)
                && name != b"node_modules"
            {
                below.push(path(name).to_owned());
            }
        }
        // An ignored directory can hold a whole build. Its entries are enough.
        if depth < DEPTH && !self.opaque.contains(&rel) {
            for name in below {
                // One that cannot be opened or read stays unread, no more.
                if let Ok(fd) = fs::openat(dir.fd()?, &name, super::inspect::FLAGS, Mode::empty()) {
                    let _ = self.read(rel.join(name), fd, depth + 1);
                }
            }
        }
        self.read.push((rel, names));
        Ok(())
    }
}

impl Launch {
    /// The directories, without what was in them. Leaves none here.
    pub fn take_still(&mut self) -> Still {
        std::mem::take(&mut self.still)
    }

    /// The run overlapped another that says it wrote `scratch`.
    pub fn share(&mut self, scratch: &Scratch) {
        let names = scratch.files.values().flat_map(HashMap::keys);
        self.shared.extend(names.map(|p| fold(Path::new(p))));
    }
}

/// `Launch` with folded names, built only for a run with scratch.
struct Stood<'a> {
    shared: &'a BTreeSet<PathBuf>,
    read: HashMap<PathBuf, HashSet<PathBuf>>,
    members: HashSet<PathBuf>,
    above: HashSet<PathBuf>,
}

impl<'a> Stood<'a> {
    fn new(ledger: &Ledger, launch: &'a Launch) -> io::Result<Self> {
        let mut read = HashMap::new();
        let mut twice = vec![];
        for (dir, raw) in &launch.read {
            let dir = fold(dir);
            let mut names = HashSet::new();
            for name in raw.split_inclusive(|&b| b == 0) {
                let name = fold(path(&name[..name.len() - 1]));
                // Two directories under one folded name: neither speaks for both.
                if names.contains(&name) {
                    twice.push(dir.join(&name));
                }
                names.insert(name);
            }
            read.insert(dir, names);
        }
        for dir in twice {
            read.remove(&dir);
        }
        let mut members = HashSet::new();
        let mut above = HashSet::new();
        for &id in &launch.names.members.ids {
            let name = fold(path(ledger.paths().require(id)?));
            for dir in name.ancestors().skip(1) {
                // A known directory was added with every directory above it.
                if !above.insert(dir.to_owned()) {
                    break;
                }
            }
            members.insert(name);
        }
        Ok(Self {
            shared: &launch.shared,
            read,
            members,
            above,
        })
    }

    /// The topmost part of this name that nothing had at launch. Proved by its
    /// directory, which was read to its end and does not have it.
    fn missing(&self, name: &Path) -> Option<PathBuf> {
        // A caseless disk also ignores how Unicode composes a name.
        if cfg!(target_os = "macos") && !name.as_os_str().is_ascii() {
            return None;
        }
        let rel = &fold(name);
        // A deleted tracked file is absent, but git still tracks it.
        if self.above.contains(rel)
            || rel
                .ancestors()
                .any(|p| self.members.contains(p) || self.shared.contains(p))
            || self
                .shared
                .range(rel.clone()..)
                .next()
                .is_some_and(|p| p.starts_with(rel))
        {
            return None;
        }
        let mut dir = PathBuf::new();
        for (depth, part) in rel.iter().enumerate() {
            if !self.read.get(&dir)?.contains(Path::new(part)) {
                return Some(name.iter().take(depth + 1).collect());
            }
            dir.push(part);
        }
        None
    }
}

fn strings<'a>(row: &'a Value, field: &str) -> impl Iterator<Item = &'a str> {
    let items = row.get(field).and_then(Value::as_array);
    items.into_iter().flatten().filter_map(Value::as_str)
}

impl Listing {
    /// Call before the run is sent. `None` is no knowledge, never an empty tree.
    pub(crate) fn launch(&self) -> Option<Launch> {
        self.read_launch(TOTAL).ok().flatten()
    }

    fn read_launch(&self, total: usize) -> io::Result<Option<Launch>> {
        let Some(names) = self.names.clone() else {
            return Ok(None);
        };
        let root = Root::open(&self.repo.root)?;
        let mut walk = Walk {
            opaque: &names.opaque,
            left: total,
            read: vec![],
            still: Still::new(&self.repo.root),
        };
        walk.read(PathBuf::new(), root.fd.try_clone()?, 0)?;
        let Walk { read, still, .. } = walk;
        root.verify(&self.repo.root)?;
        Ok(Some(Launch {
            names,
            read,
            shared: BTreeSet::new(),
            still,
        }))
    }

    /// The reported paths that did not exist at launch and that the stable
    /// leaves out: (B) one the run both read and wrote (`rewritten`), or
    /// (A) one git ignores below a directory the run wrote (`written`). A name
    /// two files of this report claim is no file's own.
    pub(crate) fn scratch(
        &self,
        ledger: &Ledger,
        launch: &Launch,
        rows: &[Value],
    ) -> io::Result<Scratch> {
        let mut claims = vec![];
        for row in rows {
            let Some(file) = TestFileRef::from_json(&row["testFile"]) else {
                continue;
            };
            let mut seen = HashSet::new();
            for p in strings(row, "rewritten") {
                if seen.insert(p) {
                    claims.push((file.clone(), p, false));
                }
            }
            let written: HashSet<_> = strings(row, "written").map(Path::new).collect();
            if written.is_empty() {
                continue;
            }
            for p in strings(row, "paths").chain(strings(row, "directories")) {
                let made = |dir: &Path| written.contains(dir);
                if Path::new(p).ancestors().skip(1).any(made) && seen.insert(p) {
                    claims.push((file.clone(), p, true));
                }
            }
        }
        if claims.is_empty() {
            return Ok(Scratch::default());
        }
        let mut writers = HashMap::new();
        for (_, p, _) in &claims {
            *writers.entry(fold(Path::new(p))).or_insert(0) += 1;
        }
        let stood = Stood::new(ledger, launch)?;
        let root = Root::open(&self.repo.root)?;
        let mut input = vec![];
        let mut own = vec![];
        for claim in claims {
            let (_, p, ignored) = &claim;
            let rel = Path::new(p);
            if validate(p.as_bytes()).is_err()
                || writers[&fold(rel)] > 1
                || matches!(root.inspect(rel)?, Entry::Outside)
            {
                continue;
            }
            let Some(top) = stood.missing(rel) else {
                continue;
            };
            if *ignored {
                input.extend_from_slice(b"./");
                input.extend_from_slice(p.as_bytes());
                input.push(0);
            }
            own.push((claim, top));
        }
        let raw = self.repo.tree()?.raw_ignored(&input)?;
        let ignored: HashSet<_> = git::records(&raw)?
            .filter_map(|name| name.strip_prefix(b"./"))
            .collect();
        let mut files = HashMap::<_, HashMap<_, _>>::new();
        for ((file, p, ask), top) in own {
            if !ask || ignored.contains(p.as_bytes()) {
                files.entry(file).or_default().insert(p.to_owned(), top);
            }
        }
        Ok(Scratch {
            root: self.repo.root.clone(),
            files,
        })
    }
}

#[cfg(test)]
mod tests;
