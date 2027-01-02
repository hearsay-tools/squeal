//! 032-1082: a worktree of a clone takes over the walks that another one made.
//! A new worktree waited for a walk of every test file before it could look up
//! a single result: 16 of 21 s on a busy machine.
//!
//! A walk is taken only where everything that led its imports there is the same
//! here, read from this worktree's own files (`print.rs`). Whatever cannot be
//! compared is walked here, never trusted. A taken walk is dropped by an edit as
//! any other (`scan/cache.rs`), and this worktree makes its own afterwards, in
//! the background (`confirm.rs`), unless it did so before (`marks.rs`).
//!
//! Only Vitest from version 4 on says what leads its imports
//! (`src/runners/vitest/shared-walk.ts`); any other runner walks.
mod aliases;
mod confirm;
pub(super) use confirm::Unconfirmed;
mod marks;
pub use marks::WalkMark;
mod print;
use super::*;
use aliases::Aliases;
use marks::{Here, Marks};
use print::{Digest, Printed, Rules, Tree, texts};
use squeal_keys::packages::{Fingerprints, RunnerPackages};
use squeal_wire::runner::{Closure, Environment, Session, WalkSettings};
use std::{
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError, channel},
    },
    thread,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

/// What the walks of a project are kept under: everything that is the same for
/// all its test files.
pub type WalkScope = [u8; 32];
/// What led the imports of one walk.
pub type WalkPrint = [u8; 32];

/// The walks that the worktrees of a clone made. A cache: any of them may be
/// gone, and a failed read or write only means that files are walked.
pub trait WalkStore: Send + Sync {
    fn is_empty(&self) -> bool;
    /// The newest few of each file, the newest first.
    fn read(
        &self,
        scope: &WalkScope,
        files: &HashSet<&TestFileRef>,
    ) -> io::Result<Vec<(WalkPrint, Closure)>>;
    /// All of them or none.
    fn write(&self, walks: &[(WalkScope, WalkPrint, Closure)]) -> io::Result<()>;
    /// What `mark` was told for the worktree at this path, or less.
    fn marks(&self, root: &Path) -> HashSet<WalkMark>;
    fn mark(&self, root: &Path, new: &[WalkMark]) -> io::Result<()>;
}

/// The clock of a file system moves in steps of some milliseconds.
const STEP_NS: i128 = 50_000_000;

/// Since 1970, as a file's times are.
fn now() -> i128 {
    since_1970(SystemTime::now())
}

fn since_1970(time: SystemTime) -> i128 {
    let since = time.duration_since(UNIX_EPOCH);
    since.map_or(0, |t| i128::try_from(t.as_nanos()).unwrap_or_default())
}

/// A question to a runner.
#[derive(Clone, Copy)]
struct Asked {
    at: i128,
    /// When that runner started. It keeps where an import led it, and nothing
    /// tells it of a file that came later and would take the import over.
    runner: i128,
}

impl Asked {
    /// Now.
    fn of(runner: SystemTime) -> Self {
        Self {
            at: now() - STEP_NS,
            runner: since_1970(runner) - STEP_NS,
        }
    }
}

type Log = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Clone)]
struct Project {
    name: String,
    folder: String,
    /// All that the runner said about it that is the same in another worktree.
    said: Digest,
    files: Vec<String>,
    walks: WalkSettings,
    aliases: Arc<Aliases>,
    /// Its own plugins can have changed what leads the imports, and it is not
    /// seen whether they did.
    doubted: bool,
}

impl Project {
    fn of(env: &Environment) -> Option<Self> {
        let (r, walks) = (&env.runner, env.walks.clone()?);
        let packages = format!("{:?} {:?}", env.packages, env.roots);
        let said = [
            env!("CARGO_PKG_VERSION"),
            &r.project,
            &r.runner_name,
            &r.runner_version,
            &r.adapter_version,
            &r.resolved_config,
            env.root.as_deref().unwrap_or_default(),
            &packages,
            &walks.settings,
        ];
        let lists = [&walks.targets, &walks.folders].into_iter().flatten();
        Some(Self {
            name: r.project.clone(),
            folder: env.root.clone().unwrap_or_default(),
            said: texts(said.into_iter().chain(lists.map(String::as_str))),
            files: r.files.clone(),
            aliases: Arc::new(Aliases::of(&walks.settings)),
            doubted: aliases::is_doubted(&walks.settings) || !print::is_plain(&walks.settings),
            walks,
        })
    }
}

/// By project. None: nothing of that project can be compared.
type Scopes = HashMap<String, WalkScope>;

/// What a worktree was found to be.
#[derive(Clone, Debug, Default, PartialEq)]
struct Seen {
    scopes: Scopes,
    /// None: nothing that it makes is remembered.
    here: Option<Here>,
}

/// The worktree as it is now, and what its projects are kept under.
fn look(root: &Path, node: &str, projects: &[Project]) -> Option<(Tree, Seen)> {
    let mut tree = Tree::new(root).ok()?;
    let whole = tree.whole().ok()?;
    let mut installs = Fingerprints::default();
    let mut scopes = Scopes::new();
    let here = Here::look(root, node, projects);
    for p in projects {
        let source = crate::install::DiskInstall::new(root).ok()?;
        let install = installs.of(&source, &p.folder).ok()?;
        // Without a lockfile nothing tells which packages are installed.
        if source.finish().is_err() || install == "none" {
            continue;
        }
        let Ok(files) = tree.files(&p.files) else {
            continue;
        };
        let served = p.walks.folders.iter().map(|f| tree.served(f));
        let Ok(served) = served.collect::<Result<Vec<_>, _>>() else {
            continue;
        };
        let mut parts = vec![&whole[..], &p.said, &files, install.as_bytes()];
        parts.extend(served.iter().map(|d| &d[..]));
        // Each part but one has a fixed length.
        scopes.insert(p.name.clone(), squeal_keys::digest::sha256(&parts));
    }
    Some((tree, Seen { scopes, here }))
}

/// The walks that stand here.
#[derive(Default)]
struct Taken {
    walks: Vec<Closure>,
    /// Of these files it is one that this worktree has made itself.
    own: HashSet<TestFileRef>,
    /// Test files with a stored walk, but none that stands here.
    refused: usize,
}

fn take(
    store: &dyn WalkStore,
    root: &Path,
    tree: &mut Tree,
    seen: &Seen,
    projects: &[Project],
    files: &[TestFileRef],
) -> Taken {
    let mut taken = Taken::default();
    let known = store.marks(root);
    let mut marks = seen.here.as_ref().map(Marks::of);
    for p in projects {
        let Some(scope) = seen.scopes.get(&p.name) else {
            continue;
        };
        let own = files.iter().filter(|f| f.project == p.name).collect();
        let Ok(found) = store.read(scope, &own) else {
            continue;
        };
        let (mut had, mut stands) = (HashSet::new(), HashSet::new());
        for (print, walk) in found {
            had.insert(walk.test_file.clone());
            if stands.contains(&walk.test_file) {
                continue;
            }
            let here = printed(tree, &walk, p);
            if let Ok(here) = here
                && here.print == print
            {
                stands.insert(walk.test_file.clone());
                let mark = |m: &mut Marks<'_>, proof| m.mark(scope, proof, &walk);
                if let Some(proof) = here.proof
                    && !known.is_empty()
                    && let Some(mark) = marks.as_mut().and_then(|m| mark(m, &proof.digest))
                    && known.contains(&mark)
                {
                    taken.own.insert(walk.test_file.clone());
                }
                taken.walks.push(walk);
            }
        }
        taken.refused += had.len() - stands.len();
    }
    taken
}

#[derive(Default)]
struct Keep {
    /// Another worktree may take these over. It makes its own afterwards.
    rows: Vec<(WalkScope, WalkPrint, Closure)>,
    /// Of each, what its mark rests on. Only if the runner that made it saw all
    /// that this and the scope say, so that the walk needs no second look: nothing
    /// of it is newer than that runner, which started with this scope.
    proofs: Vec<Option<Digest>>,
}

/// What each runner started with, by when it started: the first reading since.
type First = HashMap<i128, Seen>;

/// What to keep of the walks that were asked for here. `before` was read before
/// the first of them was.
fn keepable(
    tree: &mut Tree,
    (before, now): (&Seen, &Seen),
    first: &First,
    projects: &[Project],
    walks: Vec<(Closure, Asked)>,
) -> Keep {
    let (before, here, now) = (&before.scopes, &now.here, &now.scopes);
    let mut keep = Keep::default();
    for (walk, asked) in walks {
        let name = &walk.test_file.project;
        let Some(p) = projects.iter().find(|p| p.name == *name) else {
            continue;
        };
        let (Some(scope), true) = (now.get(name), now.get(name) == before.get(name)) else {
            continue;
        };
        if is_lost(tree, &walk) {
            continue;
        }
        let print = printed(tree, &walk, p);
        let Ok(Printed {
            print,
            changed,
            proof,
        }) = print
        else {
            continue;
        };
        // Otherwise the walk may have found another file than the print.
        if changed < asked.at && (walk.imports.iter().flatten()).all(|i| tree.has(&i.path, &i.sha1))
        {
            let same = |f: &Seen| f.scopes.get(name) == Some(scope) && f.here == *here;
            let proof = proof
                .filter(|proof| proof.changed.max(tree.newest) < asked.runner)
                .filter(|_| first.get(&asked.runner).is_some_and(same));
            keep.proofs.push(proof.map(|proof| proof.digest));
            keep.rows.push((*scope, print, walk));
        }
    }
    keep
}

/// That this worktree has made these. Nothing if it is not the one any more
/// that they were asked for in.
fn marked(before: &Seen, now: &Seen, keep: &Keep) -> Vec<WalkMark> {
    let Some(here) = now.here.as_ref().filter(|_| now.here == before.here) else {
        return vec![];
    };
    let mut marks = Marks::of(here);
    let rows = keep.rows.iter().zip(&keep.proofs);
    rows.filter_map(|((scope, _, walk), proof)| marks.mark(scope, proof.as_ref()?, walk))
        .collect()
}

fn printed(tree: &mut Tree, walk: &Closure, p: &Project) -> print::Decided<Printed> {
    let packages = walk.packages.iter().flat_map(|all| &all.imports);
    let packages = packages.filter_map(|i| Some((&*i.from, i.name.as_str()?)));
    // It may be a file here that is not there, and no path tells.
    let mut builtins = walk.packages.iter().flat_map(|all| &all.builtins);
    if packages.clone().any(|(_, name)| p.aliases.take(name))
        || builtins.any(|name| p.aliases.take_builtin(name))
        || p.aliases.take_paths() && led_nowhere(tree, walk)
    {
        return Err(print::Undecided);
    }
    let paths = walk.paths.iter().map(|p| &**p);
    let rules = Rules {
        targets: &p.walks.targets,
        doubted: p.doubted,
    };
    tree.print(paths, packages, walk.imports.iter().flatten(), &rules)
}

/// It has an import of a path where nothing is.
fn led_nowhere(tree: &Tree, walk: &Closure) -> bool {
    let imports = walk.imports.iter().flatten();
    let mut to = imports.flat_map(|i| i.static_paths.iter().chain(&i.dynamic));
    to.any(|to| tree.is_free(to))
}

/// It read something that its lists do not name. An import that led nowhere is
/// in them: a file with each path that it could be, a package with its name. One
/// by an alias is a name too, which `printed` does not compare.
fn is_lost(tree: &Tree, walk: &Closure) -> bool {
    let (Some(imports), Some(packages)) = (&walk.imports, &walk.packages) else {
        return true;
    };
    if walk.own_walk || walk.globs.is_some() {
        return true;
    }
    let read: HashSet<&str> = imports.iter().map(|i| &*i.path).collect();
    let named: HashSet<&str> = walk.paths.iter().map(|p| &**p).collect();
    let nowhere = |to: &str| named.contains(to) && tree.is_free(to);
    let led = |i: &squeal_wire::runner::FileImports| {
        let mut to = i.static_paths.iter().chain(&i.dynamic);
        to.all(|to| read.contains(&**to) || nowhere(to))
    };
    !read.contains(&*walk.test_file.path)
        || !imports.iter().all(|i| led(i))
        || packages.imports.iter().any(|p| p.name.as_str().is_none())
}

fn copy(c: &Closure) -> Closure {
    Closure {
        test_file: c.test_file.clone(),
        paths: c.paths.clone(),
        packages: c.packages.clone(),
        imports: c.imports.clone(),
        globs: None,
        own_walk: c.own_walk || c.globs.is_some(),
    }
}

/// The same walk, in whatever order its lists came. Every field is named here, so
/// a new one has to be thought of.
fn same(a: &Closure, b: &Closure) -> bool {
    let Closure {
        test_file,
        paths,
        packages,
        imports,
        globs,
        // Only says that the lists do not name all. Such a walk is never stored.
        own_walk: _,
    } = a;
    let loaded = match (packages, &b.packages) {
        (Some(a), Some(b)) => {
            let RunnerPackages {
                imports,
                builtins,
                // Of the runner itself. A key has them from its environment.
                runner: _,
            } = a;
            alike(imports, &b.imports) && alike(builtins, &b.builtins)
        }
        (a, b) => a.is_none() && b.is_none(),
    };
    let modules = match (imports, &b.imports) {
        (Some(a), Some(b)) => alike(a, b),
        (a, b) => a.is_none() && b.is_none(),
    };
    let listed = globs.is_none() && b.globs.is_none();
    *test_file == b.test_file && listed && loaded && modules && alike(paths, &b.paths)
}

/// The same items as often, in any order.
fn alike<T: Eq + std::hash::Hash>(a: &[T], b: &[T]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    // Mostly the order is the same too, and test files share their modules.
    let first = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    let (a, b) = (&a[first..], &b[first..]);
    let mut left = HashMap::<&T, usize>::with_capacity(a.len());
    for item in a {
        *left.entry(item).or_default() += 1;
    }
    b.iter().all(|item| match left.get_mut(item) {
        Some(n) if *n > 0 => {
            *n -= 1;
            true
        }
        _ => false,
    })
}

/// A question to the store that another thread answers.
pub(super) struct Stored {
    answer: Receiver<Taken>,
    since: Instant,
}

/// What one scan does with it.
#[derive(Default)]
pub(super) struct Walks {
    pub on: Option<On>,
    /// Asked of the runner, and when. Not stored yet.
    asked: HashMap<TestFileRef, Asked>,
    /// The same, to confirm one that is stored. Not marked yet.
    again: HashMap<TestFileRef, Asked>,
    /// Read while the first of `asked` waited.
    before: Option<Receiver<Seen>>,
    known: Seen,
    /// Which Node makes the walks.
    node: String,
    /// When `before` was asked for.
    since: i128,
    /// The runner that `before` was asked for.
    reader: i128,
    /// A runner that has none here gives no marks.
    first: First,
    pub unconfirmed: confirm::Unconfirmed,
    /// The last question to the store was for a whole listing.
    whole: bool,
    /// The same, until the listing is published.
    fresh: bool,
    taken: usize,
    own: usize,
    refused: usize,
    always: usize,
    walked: usize,
}

#[derive(Clone)]
pub(super) struct On {
    pub store: Arc<dyn WalkStore>,
    pub root: PathBuf,
    pub log: Log,
    pub ring: squeal_wire::Ring,
}

impl Walks {
    /// The store may have some of these. None: walk them.
    pub fn ask(
        &mut self,
        host: &Session,
        envs: &[&Environment],
        mut files: Vec<TestFileRef>,
    ) -> Option<Stored> {
        files.retain(|f| !self.unconfirmed.was_refuted(f));
        let on = self.on.clone()?;
        let projects: Vec<_> = envs.iter().copied().filter_map(Project::of).collect();
        if projects.is_empty() || files.is_empty() {
            return None;
        }
        self.whole = true;
        self.fresh = true;
        if !self.know() {
            // Nobody reads that answer, and the next one is not the first.
            self.first.entry(self.reader).or_default();
            self.asked.clear();
            self.again.clear();
        }
        let of = &host.started().host;
        self.reader = Asked::of(host.began()).runner;
        self.node = format!("{:?} {:?} {:?}", of.node_version, of.platform, of.arch);
        let node = self.node.clone();
        self.since = now();
        let (reply, answer) = channel();
        let (tell, before) = channel();
        self.before = Some(before);
        let nothing = on.store.is_empty();
        let work = move || {
            let Some((mut tree, seen)) = look(&on.root, &node, &projects) else {
                return;
            };
            if !nothing {
                let taken = take(&*on.store, &on.root, &mut tree, &seen, &projects, &files);
                let _ = reply.send(taken);
                (on.ring)();
            }
            let _ = tell.send(seen);
        };
        let started = thread::Builder::new()
            .name("shared-walks".into())
            .spawn(work);
        // Nobody waits for a store without walks.
        (started.is_ok() && !nothing).then(|| Stored {
            answer,
            since: Instant::now(),
        })
    }

    /// None: not answered yet.
    pub fn answered(&mut self, stored: &Stored, budget: Duration) -> Option<Vec<Closure>> {
        let taken = match stored.answer.try_recv() {
            Ok(taken) => taken,
            Err(TryRecvError::Empty) if stored.since.elapsed() < budget => return None,
            Err(_) => Taken::default(),
        };
        self.refused = taken.refused;
        (self.taken, self.own) = (taken.walks.len(), taken.own.len());
        for walk in &taken.walks {
            if !taken.own.contains(&walk.test_file) {
                self.unconfirmed.take(&walk.test_file);
            } else {
                self.unconfirmed.know(&walk.test_file);
            }
        }
        Some(taken.walks)
    }

    /// Before the runner, which started then, is asked for a walk.
    pub fn asks(&mut self, file: &TestFileRef, runner: SystemTime) {
        self.walked += 1;
        self.again.remove(file);
        if self.can_keep() {
            self.asked.insert(file.clone(), Asked::of(runner));
        }
    }
    fn can_keep(&self) -> bool {
        self.before.is_some() || !self.known.scopes.is_empty()
    }
    /// The walk that was asked for then is the one that was taken over.
    fn made_again(&mut self, file: TestFileRef, asked: Asked) {
        if self.can_keep() {
            self.again.insert(file, asked);
        }
    }

    /// Whether this listing asked the store. Once.
    pub fn asked_store(&mut self) -> bool {
        std::mem::take(&mut self.fresh)
    }

    /// Reads what the last question found the worktree to be. False: not yet.
    fn know(&mut self) -> bool {
        let Some(before) = &self.before else {
            return true;
        };
        let now = match before.try_recv() {
            Ok(now) => now,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Seen::default(),
        };
        self.first.entry(self.reader).or_insert_with(|| now.clone());
        if now != self.known {
            // The older ones were asked for in another worktree, so to say.
            let first = self.since - STEP_NS;
            self.asked.retain(|_, asked| asked.at >= first);
            self.again.retain(|_, asked| asked.at >= first);
            self.known = now;
        }
        self.before = None;
        true
    }

    /// Its answer.
    pub fn walk(&mut self, walk: &Closure) {
        self.unconfirmed.drop(&walk.test_file);
        if walk.own_walk || walk.globs.is_some() || walk.imports.is_none() {
            self.always += 1;
            self.asked.remove(&walk.test_file);
        }
    }

    /// The listing of a runner is done.
    pub fn listed(&mut self) {
        if let Some(on) = &self.on
            && std::mem::take(&mut self.whole)
        {
            (on.log)(&format!(
                "walks of test files: {} taken over from other worktrees, {} refused, \
                 {} always made here; {} made here in all; \
                 {} of those taken over were made here before",
                self.taken, self.refused, self.always, self.walked, self.own
            ));
        }
        (self.taken, self.refused, self.always, self.walked) = (0, 0, 0, 0);
        self.own = 0;
    }
}

impl WorktreeEngine {
    /// The other worktrees of the clone share these walks.
    pub fn share_walks(&mut self, store: Arc<dyn WalkStore>) {
        self.walks.on = Some(On {
            store,
            root: self.reg.env.root().into(),
            log: self.reg.log_host.clone(),
            ring: self.reg.ring.clone(),
        });
    }

    /// Stores what this worktree has walked, and marks it as made here: after a
    /// whole listing, when all is confirmed, and once before a rest, so that an
    /// edit costs nothing.
    pub(super) fn keep_walks_for_others(&mut self) {
        let walks = &mut self.walks;
        let Some(on) = walks.on.clone() else {
            return;
        };
        let known = walks.know();
        let mut asked = std::mem::take(&mut walks.asked);
        let again = std::mem::take(&mut walks.again);
        let stored: HashSet<_> = again.keys().cloned().collect();
        asked.extend(again);
        if !known {
            asked.retain(|_, asked| asked.at >= walks.since - STEP_NS);
        }
        if asked.is_empty() || known && walks.known.scopes.is_empty() {
            return;
        }
        let node = walks.node.clone();
        let (reader, mut first) = (walks.reader, walks.first.clone());
        let (mut projects, mut own) = (vec![], vec![]);
        for part in self.cache.values() {
            projects.extend(part.environments().iter().filter_map(Project::of));
            let walked = asked
                .iter()
                .filter_map(|(f, asked)| Some((part.walk(f)?, asked)));
            own.extend(walked.map(|(walk, asked)| (copy(walk), *asked)));
        }
        if projects.is_empty() || own.is_empty() {
            return;
        }
        let (tell, before) = channel();
        let before = if known {
            let _ = tell.send(walks.known.clone());
            before
        } else {
            // A short listing ends first. The thread waits, and tells it on.
            walks.before.replace(before).expect("a question")
        };
        let work = move || {
            let before = before.recv().unwrap_or_default();
            let _ = tell.send(before.clone());
            if before.scopes.is_empty() {
                return;
            }
            first.entry(reader).or_insert_with(|| before.clone());
            let all = own.len();
            let new = own.iter().filter(|(w, _)| !stored.contains(&w.test_file));
            let new = new.count();
            let Some((mut tree, now)) = look(&on.root, &node, &projects) else {
                return;
            };
            let mut keep = keepable(&mut tree, (&before, &now), &first, &projects, own);
            let marks = marked(&before, &now, &keep);
            let late = keep.proofs.iter().filter(|p| p.is_none()).count();
            let log = |said: String| (on.log)(&format!("walks of test files: {said}"));
            if new > 0 {
                let rows = &mut keep.rows;
                rows.retain(|(_, _, walk)| !stored.contains(&walk.test_file));
                log(match on.store.write(rows) {
                    Ok(()) => format!("{} of {new} stored for other worktrees", rows.len()),
                    Err(e) => format!("not stored for other worktrees: {e}"),
                });
            }
            // A mark without its walk says nothing, so a failed write is no harm.
            log(match on.store.mark(&on.root, &marks) {
                Ok(()) if late == 0 => format!("{} of {all} marked as made here", marks.len()),
                Ok(()) => format!(
                    "{} of {all} marked as made here, {late} not: an import of another kind, or a change since",
                    marks.len()
                ),
                Err(e) => format!("not marked as made here: {e}"),
            });
        };
        // Without it the others walk themselves.
        let _ = thread::Builder::new()
            .name("shared-walks".into())
            .spawn(work);
    }
}

#[cfg(test)]
mod tests;
