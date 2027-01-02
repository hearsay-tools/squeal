//! Observe git scope and reconcile one native batch. Publish only after ack.
mod again;
mod declared;
mod git;
pub(crate) use git::{IgnoreLists, Index as GitIndex};
mod inspect;
mod leads;
mod missing;
mod recorded;
pub(crate) use leads::{Inside, Leads, Loaded, Place, within};
pub use recorded::Folders;
mod scratch;
mod settled;
mod split;
mod still;
mod subscription;
mod top;
mod trees;
pub(crate) use trees::There;
mod views;
pub(crate) use scratch::{Git, Launch, Own, Scratch, Unmoved, gone};
pub(crate) use subscription::repeats;
use subscription::{Around, Synced};
pub use top::Stamp;

use crate::{
    paths::PathId,
    revision::{Batch, Candidate, Content, Disk, Ledger, Staged, Trigger},
};
use git::{Repository, Status};
use inspect::{Entry, Root};
use squeal_watch::{Batch as Hints, Entries, Watch, WatchSpec};
use squeal_worktree::WorktreeEnv;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    ffi::OsStr,
    io,
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

fn path(bytes: &[u8]) -> &Path {
    Path::new(OsStr::from_bytes(bytes))
}

/// Is this the name of `dir`, or of something in it?
fn is_in(name: &[u8], dir: &[u8]) -> bool {
    let rest = name.strip_prefix(dir);
    dir.is_empty() || rest.is_some_and(|rest| matches!(rest, [] | [b'/', ..]))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Scope {
    Listed,
    Excluded,
    CheckIgnore,
}

#[derive(Clone, Default, PartialEq)]
struct Rules {
    /// A link below an ignored directory is not a Git member.
    unlisted_links: BTreeSet<PathId>,
    links: BTreeMap<PathId, u64>,
    /// Links and submodules that are listed. To Git both are entries.
    leading: BTreeSet<PathId>,
    executable: BTreeSet<PathId>,
    held: BTreeSet<PathId>,
    /// Git members an accepted look left behind a repository or link boundary.
    outside: BTreeSet<PathId>,
    /// Exact inputs with no file, but with a directory in their place.
    standing: BTreeSet<PathId>,
    /// Members and exact inputs in a folder that this user may not open, and
    /// such a folder itself: a remote machine does not get it. They
    /// count as absent, and `closed` says why no result may rest on that.
    closed: BTreeSet<PathId>,
    /// Those folders, as git names them.
    shut: Vec<Vec<u8>>,
    /// Exact inputs in a nested repository, and the folders named there.
    nested: BTreeSet<PathId>,
    folders: BTreeSet<PathId>,
}

impl Rules {
    fn link(&self, id: PathId) -> bool {
        self.leading.contains(&id) || self.unlisted_links.contains(&id)
    }
}

pub struct Listing {
    registration: Arc<()>,
    membership: Option<Arc<git::Membership>>,
    repo: Repository,
    synced: Option<Synced>,
    extras: Option<BTreeSet<PathId>>,
    rules: Rules,
    full: bool,
    /// Registered by name. `views` also holds what the trees reach.
    named: BTreeSet<views::Directory>,
    views: views::Views,
    views_at: i64,
    trees: trees::Trees,
    declared: declared::Declared,
    /// See `Root::moving`.
    moving: bool,
    /// How many threads the next looks may use.
    threads: usize,
    /// How often `below` went over all files. Diagnostic only.
    searches: std::cell::Cell<u64>,
    /// How often a look asked git for the files. Diagnostic only.
    git_looks: std::cell::Cell<u64>,
    /// The next look may take `membership` as it is, if git's own files stand.
    knows_files: bool,
    /// A look took changes that the watch told, and none was accepted since.
    doubts_files: bool,
    /// On both clocks, the last look that asked git (`seldom.rs`).
    asked: Option<(u64, i64)>,
    /// Somebody reads git's names beside the looks, so a look keeps them.
    reads_names: std::cell::Cell<bool>,
    /// Nothing came since the last look began.
    names_stand: bool,
    /// From the last look, accepted or not.
    top: top::Top,
    /// Up to which `Stamp::moved` the keys know the names, once one needs them.
    topped: Option<u64>,
    /// From the last pass, accepted or not. None after a failed one.
    names: Option<Arc<scratch::Names>>,
}

/// The names of a rule of `inputs`: first what git lists, and from `listed` on
/// what the rules name beside it.
#[derive(PartialEq)]
pub(crate) struct RawPaths {
    pub raw: Arc<Vec<u8>>,
    pub listed: usize,
    /// The folders that git could not open, each with a slash: the tracked names
    /// in them are in `raw`, and no other (032-1321).
    pub shut: Vec<Vec<u8>>,
}

#[must_use = "acknowledge the pass after writing, or request reconciliation"]
pub struct Pass {
    registration: Arc<()>,
    membership: Option<Arc<git::Membership>>,
    revision: Staged,
    observed: trees::Observed,
    declared: declared::Found,
    /// An ignored folder by its name, a closed one with a slash.
    redeclared: Vec<String>,
    rules: Rules,
    names: Arc<scratch::Names>,
    top: Option<top::Top>,
    top_moved: bool,
    /// Changed names that are a link now, or were one.
    relinked: BTreeSet<PathId>,
    /// Exact inputs recorded as absent for their place alone, not looked up.
    unseen: Vec<PathId>,
    /// Exact inputs without a record, where the look found something: a folder,
    /// a pipe, or a boundary that hides what is there.
    occupied: BTreeSet<PathId>,
}

impl Pass {
    pub fn revision(&self) -> &Staged {
        &self.revision
    }
    pub(crate) fn relinked(&self, id: PathId) -> bool {
        self.relinked.contains(&id)
    }
    pub(crate) fn unseen(&self) -> &[PathId] {
        &self.unseen
    }
    pub(crate) fn occupied(&self, id: PathId) -> bool {
        self.occupied.contains(&id)
    }
}

impl Listing {
    pub(crate) fn set_deadline(&mut self, deadline: Option<std::time::Instant>) {
        self.repo.deadline = deadline;
    }
    pub(crate) fn overdue(&self) -> bool {
        self.repo.overdue()
    }
    /// The next looks do without a proof that no folder moved meanwhile. One
    /// that nobody can read whole is then not listed, instead of an error.
    pub(crate) fn set_moving(&mut self, moving: bool) {
        self.moving = moving;
    }
    /// No more threads than this for each of the next looks. One is always there.
    pub fn set_threads(&mut self, threads: usize) {
        self.threads = threads;
    }
    /// For the next look only: nobody told of a change since the last one.
    pub(crate) fn set_known(&mut self, known: bool) {
        self.knows_files = known;
    }
    /// For the next key step only: nobody told of a change since the last look
    /// began, so git would list the same names (032-1357).
    pub(crate) fn set_names_stand(&mut self, stand: bool) {
        self.names_stand = stand;
    }
    /// Whether a look asked git so short a time ago. With `at` the time counts
    /// in which the computer slept.
    pub(crate) fn asked_within(&self, now: u64, at: Option<i64>, time: u64) -> bool {
        self.asked.is_some_and(|(then, wall)| {
            let past = at.map_or(Ok(0), |at| u64::try_from(at.saturating_sub(wall)));
            now.saturating_sub(then) < time && past.is_ok_and(|past| past < time)
        })
    }
    pub(crate) fn git_looks(&self) -> u64 {
        self.git_looks.get()
    }
    pub(crate) fn root(&self) -> &Path {
        &self.repo.root
    }
    /// Only for a present Git member, as in the sync manifest. Of those
    /// members the only non-regular files in the ledger are links.
    pub(crate) fn mode(&self, id: PathId) -> squeal_wire::tree::TreeMode {
        use squeal_wire::tree::TreeMode;
        if self.rules.leading.contains(&id) {
            TreeMode::Link
        } else if self.rules.executable.contains(&id) {
            TreeMode::Executable
        } else {
            TreeMode::Plain
        }
    }
    pub(crate) fn outside(&self, id: PathId) -> bool {
        self.rules.outside.contains(&id) && !self.rules.held.contains(&id)
    }
    /// An exact input can cross a boundary even without a file edit.
    pub(crate) fn revealed(&self, pass: &Pass) -> bool {
        !self.rules.outside.is_subset(&pass.rules.outside)
    }
    /// Whether this present file is a link, or was one before the pass. The
    /// ledger has the two alike.
    pub(crate) fn is_or_was_link(&self, pass: &Pass, id: PathId) -> bool {
        self.rules.link(id) || pass.rules.link(id)
    }
    fn exact(&self, id: PathId) -> bool {
        self.extras.as_ref().is_some_and(|ids| ids.contains(&id))
    }
    /// Did the last pass find a directory where this input names a file?
    pub(crate) fn stands(&self, id: PathId) -> bool {
        self.rules.standing.contains(&id)
    }

    pub(crate) fn has_nested(&self) -> bool {
        !self.rules.nested.is_empty()
    }
    /// Whether this input, a file or a listing, is in a nested repository.
    pub(crate) fn nested(&self, ledger: &Ledger, input: &str) -> bool {
        if input.ends_with('/') {
            return self.view_of(ledger, input).is_some_and(|v| v.nested());
        }
        let id = ledger.paths().lookup(input.as_bytes());
        id.is_some_and(|id| self.rules.nested.contains(&id))
    }

    /// Declared input membership uses the registration, not any runner's PATH.
    pub(crate) fn raw_paths(&self) -> io::Result<RawPaths> {
        self.reads_names.set(true);
        let (mut raw, shut) = match self.known_paths() {
            Some(known) => known,
            None => {
                let answer = self.repo.tree()?.raw_paths(self.moving)?;
                (Arc::new(answer.out), answer.closed)
            }
        };
        let listed = raw.len();
        for name in self.ignored() {
            Arc::make_mut(&mut raw).extend(name.bytes().chain([0]));
        }
        Ok(RawPaths { raw, listed, shut })
    }

    /// The folders that git may not open.
    pub(crate) fn shut(&self) -> &[Vec<u8>] {
        &self.rules.shut
    }
    /// The first of these names, inputs of one test file, that is in a folder
    /// this user may not open, or is such a folder that a test lists.
    pub(crate) fn closed<'a>(
        &self,
        ledger: &Ledger,
        mut names: impl Iterator<Item = &'a str>,
    ) -> Option<&'a str> {
        if self.rules.closed.is_empty() && self.rules.shut.is_empty() {
            return None;
        }
        names.find(|name| {
            let id = ledger.paths().lookup(name.as_bytes());
            let shut = |dir: &Vec<u8>| name.as_bytes().starts_with(dir);
            id.is_some_and(|id| self.rules.closed.contains(&id))
                || name.ends_with('/') && self.rules.shut.iter().any(shut)
        })
    }

    /// A positive Git answer, never inferred from a missing ledger entry.
    pub(crate) fn ignored_reads(&self, paths: &HashSet<&str>) -> io::Result<HashSet<String>> {
        let mut input = Vec::new();
        for path in paths {
            input.extend_from_slice(b"./");
            input.extend_from_slice(path.as_bytes());
            input.push(0);
        }
        let raw = self.repo.tree()?.ignored_reads(&input)?;
        git::records(&raw)?
            .map(|name| {
                let rel = name.strip_prefix(b"./").ok_or(io::ErrorKind::InvalidData)?;
                Ok(str::from_utf8(rel).map_err(io::Error::other)?.to_owned())
            })
            .collect()
    }

    /// Did git ignore this name in the last pass (`scratch::Names::ignores`)?
    pub(crate) fn git_ignores(&self, name: &str) -> bool {
        self.names.as_ref().is_some_and(|names| names.ignores(name))
    }

    /// Did git track this name in the last pass, also if the file is gone?
    pub(crate) fn git_tracks(&self, id: PathId, name: &str) -> bool {
        let names = self.names.as_ref();
        names.is_none_or(|names| names.members.tracks(id, name))
    }

    pub(crate) fn format(&self) -> squeal_keys::files::ObjectFormat {
        self.repo.format
    }

    pub fn new(env: &WorktreeEnv, timeout: Duration) -> io::Result<Self> {
        Ok(Self {
            registration: Arc::new(()),
            membership: None,
            synced: None,
            repo: Repository::new(env, timeout)?,
            extras: None,
            rules: Rules::default(),
            full: true,
            named: BTreeSet::new(),
            views: views::Views::new(),
            views_at: 0,
            trees: trees::Trees::default(),
            declared: Default::default(),
            moving: false,
            threads: 1,
            searches: Default::default(),
            git_looks: Default::default(),
            knows_files: false,
            doubts_files: true,
            asked: None,
            reads_names: Default::default(),
            names_stand: false,
            top: Default::default(),
            topped: None,
            names: None,
        })
    }

    /// Replace the exact declared/observed inputs, including currently missing files.
    /// The first call (even with no inputs) resolves membership for restored ignored rows.
    pub fn set_extras(&mut self, extras: &[PathId]) {
        let next = Some(extras.iter().copied().collect());
        if self.extras != next {
            self.full = true;
            self.registration = Arc::new(());
            self.extras = next;
        }
    }

    /// More exact inputs, which are nowhere on disk. The ledger and the watch
    /// know them already, so they need neither a full look nor a new watch.
    /// Only once `set_extras` was called, and while no pass is under way.
    pub(crate) fn expect(&mut self, names: &[PathId]) {
        self.extras.get_or_insert_default().extend(names);
    }

    /// Process one drain before the next. `now` is the watch clock; `created_at`
    /// is epoch ms. On error the next drain requires a new full observation.
    pub fn stage(
        &self,
        ledger: &mut Ledger,
        watch: &mut Watch,
        hints: &Hints,
        now: u64,
        created_at: i64,
    ) -> io::Result<Pass> {
        self.observe(
            ledger,
            watch,
            hints,
            now,
            created_at,
            &mut Around::default(),
        )
        .inspect_err(|_| subscription::failed(watch))
    }

    fn observe(
        &self,
        ledger: &mut Ledger,
        watch: &mut Watch,
        hints: &Hints,
        now: u64,
        created_at: i64,
        Around {
            synced,
            top: told_top,
        }: &mut Around,
    ) -> io::Result<Pass> {
        let mut laps = squeal_wire::probe::Laps::new("files");
        let (mut status, membership) = self.membership(ledger)?;
        laps.lap("git-list");
        let full = self.full
            || hints.reconcile
            || hints.lost.is_some()
            || ledger.head().is_none_or(|h| h.head != status.head)
            || hints.paths.iter().any(|p| {
                p.file_name()
                    .is_some_and(|n| n == ".git" || n == ".gitignore")
            });
        let trigger = if ledger.head().is_none() {
            Trigger::Start
        } else if hints.lost.is_some() {
            Trigger::DroppedEvents
        } else if hints.reconcile {
            Trigger::Interval
        } else {
            Trigger::Watch
        };
        let seed =
            ledger.head().is_none() && ledger.number() == 0 && ledger.present().next().is_none();
        let mut root = Root::open(&self.repo.root)?;
        root.moving = self.moving;
        let mut walk = inspect::Walk::default();
        let mut missing = missing::Parents::default();
        let selection =
            self.select(ledger, hints, full, &membership.ids, &status, |id, name| {
                Ok(!root.moving
                    && self.plain_absence(ledger, id)
                    && missing.below(&mut walk, &root, name)?
                    && !watch.hold_temp(now, name, false, false))
            })?;
        walk.spill();
        laps.lap(if full { "select-all" } else { "select-hints" });
        let mut rules = self.rules.clone();
        rules.standing.retain(|id| self.exact(*id));
        rules.nested.retain(|id| self.exact(*id));
        (rules.closed).retain(|id| self.exact(*id) || membership.ids.binary_search(id).is_ok());
        rules.shut = std::mem::take(&mut status.closed);
        let mut candidates = Vec::with_capacity(selection.len());
        let threads = split::Threads::new(self.threads);
        let mut inner = inspect::Walk::into_nested();
        let mut through = HashSet::new();
        let preflight = selection
            .iter()
            .any(|&(_, scope)| scope == Scope::CheckIgnore);
        let mut told = None;
        let (ignored, outside) = if preflight {
            let held = &mut rules.held;
            let (input, outside, watched) =
                walk.ignore_input(&root, ledger, &selection, watch, now, held)?;
            told = watched;
            (git::ignored(&self.repo.tree()?, ledger, &input)?, outside)
        } else {
            (BTreeSet::new(), BTreeSet::new())
        };
        laps.lap("ignored");
        let mut inspected = HashMap::with_capacity(selection.len());
        let mut unseen = Vec::new();
        let mut occupied = BTreeSet::new();
        let seen = walk.inspect_all(threads, &root, ledger, &selection)?;
        laps.lap(&format!("stat of={} threads={}", selection.len(), self.threads));
        for ((id, scope), seen) in selection.into_iter().zip(seen) {
            if preflight && rules.held.contains(&id) {
                continue;
            }
            let rel = path(ledger.paths().require(id)?);
            let mut entry = match seen {
                Some(entry) => entry,
                None => walk.inspect(&root, rel)?,
            };
            // Git never classified a path hidden by a boundary at preflight.
            if preflight
                && outside.contains(&id)
                && !matches!(entry, Entry::Outside | Entry::Closed)
            {
                return Err(inspect::moved());
            }
            // Git does not describe a nested repository, but a file there that
            // a test reads is an input. A restart asks for it again soon.
            let nested = matches!(entry, Entry::Outside)
                && (self.extras.as_ref()).map_or(ledger.record(id).is_some(), |i| i.contains(&id));
            if nested {
                entry = inner.inspect(&root, rel)?;
                through.insert(rel.to_owned());
                rules.nested.insert(id);
            } else {
                rules.nested.remove(&id);
            }
            let closed = matches!(entry, Entry::Closed);
            let beyond = closed || matches!(entry, Entry::Outside);
            let exists = matches!(entry, Entry::File(..) | Entry::Link(_));
            let excluded = scope == Scope::Excluded || nested;
            if !preflight {
                if watch.hold_temp(now, rel, exists, ledger.record(id).is_some()) {
                    rules.held.insert(id);
                    continue;
                }
                rules.held.remove(&id);
            }
            if self.exact(id) && ledger.record(id).is_none() && !matches!(entry, Entry::Missing) {
                occupied.insert(id);
            }
            // Not a held temporary, an uninspected member or a deferred
            // restart row. Remember this exception until a look reaches it.
            if beyond && !self.exact(id) {
                if scope == Scope::Listed {
                    rules.outside.insert(id);
                }
            } else {
                rules.outside.remove(&id);
            }
            rules.links.remove(&id);
            if scope != Scope::Listed && matches!(entry, Entry::Link(_)) {
                rules.unlisted_links.insert(id);
            } else {
                rules.unlisted_links.remove(&id);
            }
            if scope == Scope::Listed
                && (matches!(entry, Entry::Link(_)) || !nested && !matches!(entry, Entry::File(..)))
            {
                rules.leading.insert(id);
            } else {
                rules.leading.remove(&id);
            }
            // To a read that found nothing a directory is something. Its key
            // moves and what runs is not accepted, though no bytes changed.
            let stands = self.exact(id)
                && match entry {
                    Entry::Directory(_) => true,
                    Entry::Outside => root.repository(rel)?,
                    _ => false,
                };
            let turned = if stands {
                rules.standing.insert(id)
            } else {
                rules.standing.remove(&id)
            };
            let turned = turned
                | if closed {
                    rules.closed.insert(id)
                } else {
                    rules.closed.remove(&id)
                };
            // Git exclusion alone cannot retire a restored input before
            // discovery. Leave it unverified through the host scan fence.
            if excluded && self.extras.is_none() && exists && ledger.hash(id) == Content::Unknown {
                continue;
            }
            // A removal hint is not proof: let the ledger stat the path again.
            // Only a scope boundary proves absence without touching the file.
            if beyond || (excluded && self.extras.as_ref().is_none_or(|ids| !ids.contains(&id))) {
                // An exact input needs an answer even beyond a boundary.
                let exact = self.extras.as_ref().is_some_and(|ids| ids.contains(&id));
                if exact || ledger.record(id).is_some() {
                    let candidate = Candidate::absent(id).ignored(excluded);
                    candidates.push(candidate.turned(turned));
                }
                if exact && matches!(entry, Entry::Outside) {
                    unseen.push(id);
                }
                continue;
            }
            if matches!(entry, Entry::File(_, _, true)) {
                rules.executable.insert(id);
            } else {
                rules.executable.remove(&id);
            }
            if let Entry::File(stat, true, _) = entry {
                rules.links.insert(id, stat.inode);
            }
            if let Entry::File(stat, ..) | Entry::Link(stat) = entry {
                // `select` already removed duplicates. A reused hash changes
                // no revision state, even for an exact or excluded input.
                if ledger.reuses(id, stat) {
                    continue;
                }
                inspected.insert(id, stat);
            }
            // Excluded paths reaching here are exact inputs. Seed first
            // discovery only: the ledger still diffs every known value,
            // including an acknowledged absence or an unverified restart row.
            let candidate = if seed || excluded {
                Candidate::seed(id)
            } else {
                Candidate::file(id)
            };
            candidates.push(
                candidate
                    .ignored(excluded || ignored.contains(&id))
                    .turned(turned),
            );
        }
        laps.lap("compare");
        walk.spill();
        inner.spill();
        let names = Arc::new(scratch::Names {
            members: membership.clone(),
            opaque: std::mem::take(&mut status.excluded),
            nested: std::mem::take(&mut status.nested),
        });
        let top = self.look_top(&root, &membership, &status.ignored, watch, told_top)?;
        laps.lap("top");
        let batch = Batch {
            trigger,
            created_at,
            head: status.into_head(ledger)?,
            candidates,
        };
        missing.confirm(&mut walk, &root)?;
        let mut source = Disk::listed(&self.repo.root, &root.fd, self.repo.format, || created_at)?
            .through(through);
        let revision = ledger.stage_inspected(&mut source, batch, &inspected)?;
        laps.lap("stage");
        let pinned =
            (hints.lost.is_none() && !watch.needs_rearm() && root.trusts_times()).then_some(&walk);
        let mut observed = self.observe_views(threads, &root, ledger, &revision, pinned)?;
        laps.lap("views");
        let top_moved = self.top_moved(&top);
        observed.name_top(top_moved);
        let declared = self.observe_declared(&root, ledger, &names.opaque, hints, full)?;
        let mut redeclared = self.redeclared(&declared);
        (observed.moved).extend(redeclared.iter().map(|dir| views::listing(dir)));
        // An empty one tells it by no file, and the keys know it by its rules alone.
        let reopened = self.reopened(ledger, &rules.shut)?;
        observed.moved.extend_from_slice(&reopened);
        redeclared.extend(reopened);
        observed.first &= redeclared.is_empty();
        rules.folders = (observed.views.iter())
            .filter(|(dir, read)| {
                self.named.contains(*dir) && read.as_ref().is_some_and(|r| r.nested())
            })
            .filter_map(|(dir, _)| *dir)
            .chain(declared::folders(&declared))
            .collect();
        let excluded = &names.opaque;
        let listed = self.listed(&observed.views);
        let spec = if hints.lost.is_none()
            && !watch.needs_rearm()
            && (synced.as_ref()).is_some_and(|s| s.matches(self, ledger, excluded, &rules, &listed))
        {
            None
        } else {
            let spec = self.spec(ledger, excluded, &rules, &listed)?;
            *synced = Some(Synced::new(self, ledger, excluded, &rules, listed));
            Some(spec)
        };
        laps.lap("spec");
        walk.verify(threads, &root)?;
        inner.verify(threads, &root)?;
        root.verify(&self.repo.root)?;
        if let Some(told) = told {
            told.verify(watch)?;
        }
        if let Some(spec) = spec {
            watch.update(spec)?;
        }
        laps.lap("verify");
        let changed = revision.changes().iter().map(|c| c.path);
        let link = |id: &PathId| self.rules.leading.contains(id) || rules.leading.contains(id);
        let relinked = changed.filter(link).collect();
        Ok(Pass {
            registration: self.registration.clone(),
            membership: membership.cacheable().then_some(membership),
            revision,
            rules,
            observed,
            declared,
            redeclared,
            names,
            top: Some(top),
            top_moved,
            relinked,
            unseen,
            occupied,
        })
    }

    /// Recompute the non-git tail even on a cache hit: the ledger, held
    /// temporaries and exact inputs can change without a membership change.
    fn select(
        &self,
        ledger: &Ledger,
        hints: &Hints,
        full: bool,
        members: &[PathId],
        status: &Status,
        mut unchanged: impl FnMut(PathId, &Path) -> io::Result<bool>,
    ) -> io::Result<Vec<(PathId, Scope)>> {
        // Nearly each look has a few hints, and asks this of each file.
        let plain = |p: &PathBuf| {
            p.components()
                .collect::<PathBuf>()
                .into_os_string()
                .into_vec()
        };
        let few =
            (hints.paths.len() <= 16).then(|| hints.paths.iter().map(plain).collect::<Vec<_>>());
        let roots: HashSet<_> = hints.paths.iter().map(|p| p.as_path()).collect();
        let selected = |id| -> io::Result<bool> {
            if full {
                return Ok(true);
            }
            let name = ledger.paths().require(id)?;
            Ok(match &few {
                Some(few) => few.iter().any(|hint| is_in(name, hint)),
                None => path(name).ancestors().any(|p| roots.contains(p)),
            })
        };
        let mut ids = Vec::with_capacity(members.len());
        for &id in members {
            if selected(id)? {
                ids.push((id, Scope::Listed));
            }
        }
        for id in ledger
            .present()
            .chain(self.extras.iter().flatten().copied())
            .chain(self.rules.held.iter().copied())
        {
            if members.binary_search(&id).is_err() && selected(id)? {
                let rel = path(ledger.paths().require(id)?);
                if unchanged(id, rel)? {
                    continue;
                }
                let scope = if rel.ancestors().any(|p| status.excluded.contains(p)) {
                    Scope::Excluded
                } else {
                    Scope::CheckIgnore
                };
                ids.push((id, scope));
            }
        }
        // Keep hold_temp and ignore checks in the original PathId order.
        ids.sort_unstable();
        ids.dedup();
        Ok(ids)
    }

    pub fn accept(&mut self, ledger: &mut Ledger, pass: Pass) -> io::Result<()> {
        if !Arc::ptr_eq(&self.registration, &pass.registration) {
            return Err(io::Error::other("foreign or stale listing batch"));
        }
        let at = pass.revision.created_at();
        ledger.accept(pass.revision)?;
        self.views_at = at;
        self.membership = pass.membership;
        self.doubts_files = false;
        self.rules = pass.rules;
        self.views = pass.observed.views;
        self.trees = pass.observed.trees;
        if let Some(top) = pass.top {
            self.top = top;
        }
        if pass.top_moved {
            self.topped = Some(self.top.stamp.moved);
        }
        self.names = Some(pass.names);
        self.declared.found = pass.declared;
        self.full = false;
        Ok(())
    }
}
