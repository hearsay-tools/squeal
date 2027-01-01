//! One bounded git snapshot per drain. Only disk work is scoped to hints:
//! listing without pathspecs also finds descendants and preserves raw names.
use super::path;
use crate::{
    paths::{PathId, validate},
    revision::{HeadState, Ledger},
};
use squeal_keys::files::ObjectFormat;
use squeal_wire::tree::Tree;
use squeal_worktree::WorktreeEnv;
use std::{
    collections::{BTreeSet, HashSet},
    ffi::OsString,
    io::{self, Read},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

pub(super) struct Repository {
    pub root: PathBuf,
    git: PathBuf,
    temp: PathBuf,
    env: Vec<(OsString, OsString)>,
    timeout: Duration,
    pub deadline: Option<std::time::Instant>,
    pub format: ObjectFormat,
}

impl Repository {
    /// Who asked has no more time. That says nothing about git.
    pub fn overdue(&self) -> bool {
        (self.deadline).is_some_and(|d| d <= std::time::Instant::now())
    }

    pub fn new(env: &WorktreeEnv, timeout: Duration) -> io::Result<Self> {
        let vars: Vec<_> = env.vars().clone().into_iter().collect();
        let format = Tree {
            root: env.root(),
            git: env.git(),
            temp_dir: env.temp(),
            env: &vars,
            timeout,
        }
        .object_format()?;
        Ok(Self {
            root: env.root().into(),
            git: env.git().into(),
            temp: env.temp().into(),
            env: vars,
            timeout,
            deadline: None,
            format,
        })
    }

    pub fn tree(&self) -> io::Result<Tree<'_>> {
        // Never let git silently move up to an enclosing checkout.
        let own = self.root.join(".git");
        own.symlink_metadata()
            .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", own.display())))?;
        Ok(Tree {
            root: &self.root,
            git: &self.git,
            env: &self.env,
            temp_dir: &self.temp,
            timeout: self.deadline.map_or(self.timeout, |d| {
                self.timeout
                    .min(d.saturating_duration_since(std::time::Instant::now()))
            }),
        })
    }
}

// Cache only membership. Even a completely clean git status proves nothing
// about file bytes, hard links, ignored inputs or registered directory views.
#[derive(Clone, PartialEq)]
pub(crate) enum Index {
    Absent,
    Present {
        dev: u64,
        inode: u64,
        size: u64,
        mtime: (i64, i64),
        ctime: (i64, i64),
    },
}

fn index(root: &Path) -> Option<Index> {
    let marker = root.join(".git");
    let meta = marker.symlink_metadata().ok()?;
    let dir = if meta.is_dir() {
        marker
    } else if meta.is_file() && meta.len() <= 4096 {
        // A linked worktree has its own index, not the common directory's.
        use rustix::fs::{Mode, OFlags, open};
        let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
        let file = std::fs::File::from(open(marker, flags, Mode::empty()).ok()?);
        let mut bytes = vec![];
        if file.take(4097).read_to_end(&mut bytes).ok()? > 4096 {
            return None;
        }
        let name = bytes.strip_prefix(b"gitdir: ")?;
        let name = name.strip_suffix(b"\n").unwrap_or(name);
        root.join(path(name.strip_suffix(b"\r").unwrap_or(name)))
    } else {
        return None;
    };
    let m = match dir.join("index").symlink_metadata() {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound && dir.is_dir() => {
            return Some(Index::Absent);
        }
        Err(_) => return None,
    };
    m.is_file().then(|| Index::Present {
        dev: m.dev(),
        inode: m.ino(),
        size: m.size(),
        mtime: (m.mtime(), m.mtime_nsec()),
        ctime: (m.ctime(), m.ctime_nsec()),
    })
}

#[derive(Clone)]
pub(super) struct Membership {
    index: Option<Index>,
    lists: Option<IgnoreLists>,
    settings: Option<Settings>,
    listed: Listed,
    status: Vec<u8>,
    closed: Vec<Vec<u8>>,
    registration: Arc<()>,
    owner: Arc<()>,
    pub ids: Vec<PathId>,
    /// The entries of the worktree itself that hold or are one of them.
    pub tops: BTreeSet<Vec<u8>>,
}

/// What `git ls-files` said at that look (032-1357).
#[derive(Clone)]
enum Listed {
    NotKept,
    /// Not the same closed folders as `git status` beside it, or no answer.
    Unclear,
    Known(Names, Closed),
}
/// As `git ls-files -z` writes them.
type Names = Arc<Vec<u8>>;
/// The folders that it could not open, each with a slash.
type Closed = Vec<Vec<u8>>;

/// Git's settings about files, wherever they are written, and the list of ignored
/// files outside the worktree that they name. No event tells of those.
#[derive(Clone, PartialEq)]
pub(super) struct Settings {
    core: Vec<u8>,
    excludes: Option<(u64, u64, i64, i64, u64)>,
}

impl Repository {
    /// None: nobody can say whether they are the same later. Only a git that
    /// hangs is an error: what a look asks next would hang too, for as long again.
    fn settings(&self) -> io::Result<Option<Settings>> {
        match self.tree().and_then(|tree| tree.core_settings()) {
            Ok(core) => Ok(self.read_settings(core)),
            Err(e) if e.kind() == io::ErrorKind::TimedOut => Err(e),
            Err(_) => Ok(None),
        }
    }

    fn read_settings(&self, core: Vec<u8>) -> Option<Settings> {
        let var = |name: &str| {
            let var = self.env.iter().find(|(key, _)| key == name);
            var.map(|(_, value)| Path::new(value))
                .filter(|value| !value.as_os_str().is_empty())
        };
        // The last one counts.
        let named = (records(&core).ok()?)
            .filter_map(|entry| entry.strip_prefix(b"core.excludesfile\n"))
            .last();
        let file = match named {
            Some(b"") => None,
            Some(name) if name.starts_with(b"~/") => Some(var("HOME")?.join(path(&name[2..]))),
            // Another user's home, or git's own folder.
            Some([b'~' | b'%', ..]) => return None,
            Some(name) => Some(self.root.join(path(name))),
            None => var("XDG_CONFIG_HOME")
                .map(Path::to_owned)
                .or_else(|| Some(var("HOME")?.join(".config")))
                .map(|dir| dir.join("git/ignore")),
        };
        let excludes = match file.map(std::fs::metadata) {
            None => None,
            Some(Ok(m)) => Some((m.dev(), m.ino(), m.ctime(), m.ctime_nsec(), m.len())),
            Some(Err(e)) if e.kind() == io::ErrorKind::NotFound => None,
            Some(Err(_)) => return None,
        };
        Some(Settings { core, excludes })
    }
}

impl super::Listing {
    /// The worktree watch excludes .git. A missing or torn comparison is
    /// reason to ask git again, never evidence that a merge has ended.
    pub(crate) fn index_moved(&self) -> bool {
        let last = self.membership.as_ref().and_then(|m| m.index.as_ref());
        last.is_none() || index(&self.repo.root).as_ref() != last
    }

    pub(crate) fn git_index(&self) -> Option<Index> {
        index(&self.repo.root)
    }

    pub(crate) fn head_is(&self, commit: &str) -> io::Result<bool> {
        self.repo.tree()?.head_matches(commit)
    }

    pub(crate) fn ignore_lists(&self) -> Option<IgnoreLists> {
        let git = squeal_store::layout::resolve_common_dir(&self.repo.root).ok()??;
        Some(["info/exclude", "config"].map(|name| {
            let m = std::fs::metadata(git.join(name)).ok()?;
            Some((m.ino(), m.ctime(), m.ctime_nsec(), m.len()))
        }))
    }

    /// The files of the last accepted look, for one that comes while nobody
    /// told of a change since (`knows_files`), and HEAD, the index and git's own
    /// lists of ignored files are the same (032-1220).
    fn known(&self, ledger: &Ledger) -> io::Result<Option<(Status, Arc<Membership>)>> {
        let Some(old) = self.membership.as_ref().filter(|_| self.knows_files) else {
            return Ok(None);
        };
        if !Arc::ptr_eq(&old.owner, ledger.owner())
            || old.index.is_none()
            || old.index != index(&self.repo.root)
            || old.lists.is_none()
            || old.lists != self.ignore_lists()
            || old.settings.is_none()
            || old.settings != self.repo.settings()?
        {
            return Ok(None);
        }
        let mut status = Status::parse(&old.status)?;
        status.closed.clone_from(&old.closed);
        let head = status.head.as_deref();
        if !head.map_or(Ok(false), |head| self.head_is(head))? {
            return Ok(None);
        }
        // Inputs that are new since then are looked at on disk.
        let mut old = Membership::clone(old);
        old.registration = self.registration.clone();
        Ok(Some((status, Arc::new(old))))
    }

    /// What git would list now, from the last look, accepted or not. Only while
    /// the watch says that nothing came since that look began (`set_names_stand`).
    pub(super) fn known_paths(&self) -> Option<(Names, Closed)> {
        let members = &self.names.as_ref().filter(|_| self.names_stand)?.members;
        let Listed::Known(raw, shut) = &members.listed else {
            return None;
        };
        let same = members.cacheable()
            && members.index == index(&self.repo.root)
            && members.lists.is_some()
            && members.lists == self.ignore_lists()
            && members.settings.is_some()
            && members.settings == self.repo.settings().ok().flatten();
        same.then(|| (raw.clone(), shut.clone()))
    }

    pub(super) fn membership(&self, ledger: &mut Ledger) -> io::Result<(Status, Arc<Membership>)> {
        if let Some(known) = self.known(ledger)? {
            return Ok(known);
        }
        self.git_looks.set(self.git_looks.get() + 1);
        let before = index(&self.repo.root);
        let lists = self.ignore_lists();
        // A comparison for a hook or a wait has little time and no use for them:
        // `known` and `known_paths` ask for those of today themselves. Only one
        // that finds something reads them, after it, for the listing that follows.
        let compares = self.repo.deadline.is_some();
        let settings = if compares {
            None
        } else {
            self.repo.settings()?
        };
        // A look that may leave out a folder that moves is no proof for later.
        let keeps = self.reads_names.get() && !self.moving;
        let answer = self.repo.tree()?.raw_status(self.moving)?;
        let (raw, closed) = (answer.out, answer.closed);
        let mut status = Status::parse(&raw)?;
        status.closed.clone_from(&closed);
        let same = self.membership.as_ref().filter(|old| {
            Arc::ptr_eq(&old.owner, ledger.owner())
                && Arc::ptr_eq(&old.registration, &self.registration)
                && before.is_some()
                && old.index == before
                && old.lists == lists
                && (compares || old.settings == settings)
                && old.status == raw
                && old.closed == closed
                && index(&self.repo.root) == before
        });
        if let Some(old) = same.filter(|old| !keeps || !matches!(old.listed, Listed::NotKept)) {
            return Ok((status, old.clone()));
        }
        let answer = match (self.repo.tree()?.raw_paths(self.moving), same) {
            // Only the names to keep are missing. No look fails for them, and the
            // next ones do not try again while `git status` says the same.
            (Err(_), Some(old)) => {
                let mut old = Membership::clone(old);
                old.listed = Listed::Unclear;
                return Ok((status, Arc::new(old)));
            }
            (answer, _) => answer?,
        };
        let (paths, shut) = (answer.out, answer.closed);
        // Do not remember a torn pair: an untracked path may have gone
        // away between status and ls-files and be back at the next poll.
        let stable = before.filter(|b| Some(b) == index(&self.repo.root).as_ref());
        let mut untracked: HashSet<_> = records(&raw)?
            .filter_map(|r| r.strip_prefix(b"? ").filter(|p| !p.ends_with(b"/")))
            .collect();
        // The inverse race can list an extra name inside an ignored
        // directory. Never remember it as tracked on the next pass.
        let mut consistent = true;
        for name in records(&paths)? {
            untracked.remove(name);
            if !status.excluded.is_empty()
                && path(name).ancestors().any(|p| status.excluded.contains(p))
            {
                consistent = false;
                break;
            }
        }
        let index = stable
            .filter(|_| consistent && untracked.is_empty() && raw.len() + paths.len() <= 8 << 20);
        // Intern validates every new name. Reuse only the accepted ids, never
        // status as evidence of file content or exact input membership.
        let mut ids = records(&paths)?
            .filter(|name| !name.ends_with(b"/"))
            .map(|name| ledger.intern(name))
            .collect::<io::Result<Vec<_>>>()?;
        ids.sort_unstable();
        ids.dedup();
        let tops = records(&paths)?.map(super::top::part).collect();
        let listed = if !keeps {
            Listed::NotKept
        } else if shut.iter().collect::<BTreeSet<_>>() == closed.iter().collect() {
            Listed::Known(Arc::new(paths), shut)
        } else {
            Listed::Unclear
        };
        let settings = if compares {
            let old = self.membership.as_ref().and_then(|m| m.settings.clone());
            old.filter(|old| self.repo.settings().ok().flatten().as_ref() == Some(old))
        } else {
            settings
        };
        Ok((
            status,
            Arc::new(Membership {
                index,
                lists,
                settings,
                listed,
                status: raw,
                closed,
                registration: self.registration.clone(),
                owner: ledger.owner().clone(),
                ids,
                tops,
            }),
        ))
    }
}

impl Membership {
    /// A member that git status does not call untracked.
    pub(super) fn tracks(&self, id: PathId, name: &str) -> bool {
        let untracked = |r: &[u8]| r.strip_prefix(b"? ") == Some(name.as_bytes());
        self.ids.binary_search(&id).is_ok()
            && !records(&self.status).is_ok_and(|mut all| all.any(untracked))
    }

    pub(super) fn cacheable(&self) -> bool {
        // An absent index can stand for one comparison, not for reuse
        // of a listing across passes.
        matches!(self.index, Some(Index::Present { .. }))
    }
}

/// `info/exclude`, and the settings, which can name another such file.
pub(crate) type IgnoreLists = [Option<(u64, i64, i64, u64)>; 2];

pub(super) struct Status {
    pub head: Option<String>,
    pub excluded: BTreeSet<PathBuf>,
    /// Those of them that are a checkout of their own and not ignored.
    pub nested: BTreeSet<PathBuf>,
    /// Entries of the worktree itself that git ignores.
    pub ignored: BTreeSet<Vec<u8>>,
    /// Folders that nobody here may open (`Answer::closed`).
    pub closed: Vec<Vec<u8>>,
    dirty: bool,
    unmerged: Vec<Vec<u8>>,
}

pub fn records(raw: &[u8]) -> io::Result<impl Iterator<Item = &[u8]>> {
    if !raw.is_empty() && !raw.ends_with(&[0]) {
        return Err(invalid());
    }
    Ok(raw.split(|&b| b == 0).filter(|x| !x.is_empty()))
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid git worktree response")
}

impl super::Listing {
    /// An unnumbered pass must have the same git membership and boundaries as
    /// the accepted pass. This does not replace the final checkout check.
    pub(crate) fn same_scope(&self, pass: &super::Pass) -> bool {
        let (Some(old), Some(new)) = (&self.membership, &pass.membership) else {
            return false;
        };
        self.rules == pass.rules
            && self.rules.held.is_empty()
            && (Arc::ptr_eq(old, new) || (old.ids == new.ids && old.status == new.status))
    }

    /// HEAD moved, and git still has the same files. Which commit has them, and
    /// whether the tree is clean, is in no key. The pass compares their
    /// contents, so git's word is not needed for those.
    pub(crate) fn same_members(&self, pass: &super::Pass) -> bool {
        let (Some(old), Some(new)) = (&self.membership, &pass.membership) else {
            return false;
        };
        let scope = |raw| {
            let s = Status::parse(raw).ok()?;
            (s.head.is_some() && s.unmerged.is_empty()).then_some((s.excluded, s.ignored))
        };
        self.rules == pass.rules
            && self.rules.held.is_empty()
            && old.ids == new.ids
            && scope(&old.status).is_some_and(|before| Some(before) == scope(&new.status))
    }

    /// A checkout or index replacement vetoes a subset. An ordinary save
    /// after the pass belongs to the next revision, not this comparison.
    pub(crate) fn same_checkout(&self, pass: &super::Pass) -> io::Result<bool> {
        let then = &pass.names.members;
        let tree = self.repo.tree()?;
        let same = match &pass.revision().head().head {
            Some(head) => tree.head_matches(head)?,
            None => {
                // No commit yet. Require git to confirm the same unborn ref,
                // not just a failed attempt to resolve HEAD.
                let now = tree.branch_status()?;
                Status::parse(&now)?.head.is_none() && branch(&now)? == branch(&then.status)?
            }
        };
        Ok(same && then.index.is_some() && index(&self.repo.root) == then.index)
    }

    pub(crate) fn dirty_matches(&self, code: impl Fn(&[u8]) -> bool) -> io::Result<bool> {
        let raw = self.repo.tree()?.raw_status(false)?.out;
        Ok(records(&raw)?.any(|entry| match entry {
            [b'?', b' ', name @ ..] => code(name),
            [b'1', b' ', ..] => entry.splitn(9, |&b| b == b' ').nth(8).is_some_and(&code),
            _ => false,
        }))
    }
}

fn branch(raw: &[u8]) -> io::Result<&[u8]> {
    records(raw)?
        .find_map(|r| r.strip_prefix(b"# branch.head "))
        .filter(|name| !matches!(*name, b"" | b"(unknown)" | b"(detached)"))
        .ok_or_else(invalid)
}

impl Status {
    pub fn read(tree: &Tree<'_>) -> io::Result<Self> {
        Self::parse(&tree.raw_status(true)?.out)
    }
    fn parse(raw: &[u8]) -> io::Result<Self> {
        let mut oid = None;
        let mut excluded = BTreeSet::new();
        let mut nested = BTreeSet::new();
        let mut ignored = BTreeSet::new();
        let mut dirty = false;
        let mut unmerged = vec![];
        for entry in records(raw)? {
            match entry {
                [b'#', b' ', ..] => {
                    if let Some(head) = entry.strip_prefix(b"# branch.oid ") {
                        oid = Some(match head {
                            b"(initial)" => None,
                            hex if matches!(hex.len(), 40 | 64)
                                && hex.iter().all(u8::is_ascii_hexdigit) =>
                            {
                                Some(str::from_utf8(hex).unwrap().to_owned())
                            }
                            _ => return Err(invalid()),
                        });
                    }
                }
                [b'!', b' ', name @ ..] | [b'?', b' ', name @ ..]
                    if entry[0] == b'!' || name.ends_with(b"/") =>
                {
                    let name = name.strip_suffix(b"/").unwrap_or(name);
                    validate(name)?;
                    if entry[0] == b'!' && !name.contains(&b'/') {
                        ignored.insert(name.to_vec());
                    }
                    if entry[0] == b'?' {
                        nested.insert(path(name).to_owned());
                    }
                    excluded.insert(path(name).to_owned());
                }
                [b'u', b' ', ..] => {
                    let name = entry
                        .splitn(11, |&b| b == b' ')
                        .nth(10)
                        .ok_or_else(invalid)?;
                    validate(name)?;
                    unmerged.push(name.to_vec());
                    dirty = true;
                }
                [b'1' | b'?', b' ', ..] => dirty = true,
                _ => return Err(invalid()),
            }
        }
        Ok(Self {
            head: oid.ok_or_else(invalid)?,
            excluded,
            nested,
            ignored,
            closed: vec![],
            dirty,
            unmerged,
        })
    }
    pub fn into_head(self, ledger: &mut Ledger) -> io::Result<HeadState> {
        let conflicts = self
            .unmerged
            .iter()
            .map(|name| ledger.intern(name))
            .collect::<io::Result<_>>()?;
        Ok(HeadState {
            head: self.head,
            dirty: self.dirty,
            unmerged: Some(conflicts),
        })
    }
}

pub(super) fn ignored(
    tree: &Tree<'_>,
    ledger: &Ledger,
    input: &[u8],
) -> io::Result<BTreeSet<PathId>> {
    let raw = tree.raw_ignored(input)?;
    let mut ignored = BTreeSet::new();
    for name in records(&raw)? {
        let path = name.strip_prefix(b"./").ok_or_else(invalid)?;
        ignored.insert(ledger.paths().lookup(path).ok_or_else(invalid)?);
    }
    Ok(ignored)
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
