//! Read the acknowledged ledger and views. Disk reads here are additional
//! evidence, never a substitute for an unobserved file or directory.
use super::{
    FileKey, Index, ProjectKey, directory,
    ids::IdSet,
    index::{ClosurePath, Config, Head, Settings, Wants},
    invalid,
    names::{Each, Name, Names, nameable},
    plan::{File, Plan, Project},
};
use crate::{
    install::{DiskInstall, lockfile},
    listing::Listing,
    paths::PathId,
    revision::{Content, Ledger},
};
use squeal_json::{array, to_string};
use squeal_keys::{
    check_key::{TestFile, encode_segment, key_from_segments, runtime_identity},
    environment::{KEY_FORMAT_VERSION, environment_record},
    files::{
        ABSENT_LISTING, GIT_COMMIT_PATH, GIT_CONFIG_PATH, GIT_ENTRY_PATH, GIT_HEAD_PATH, GitEntry,
        IN_GIT, git_commit_hash, git_config_hash, git_entry_hash, git_head_hash,
    },
    js::sort_utf16,
    packages::{EntryKind, InstallSource, ReadLinked, RunnerPackages, installed_dependencies},
    walk::{ViewRead, view_line, view_of_lines},
};
mod imports;
mod memo;
mod place;
mod sums;
use memo::Graphs;
pub(super) use memo::Memo;
use place::Sides;
use std::{
    borrow::Cow,
    cell::{Cell, OnceCell},
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    io,
    sync::Arc,
};
use sums::Sums;

#[cfg(test)]
thread_local! {
    static VIEWS: Cell<usize> = const { Cell::new(0) };
}

struct Inputs<'a> {
    ledger: &'a Ledger,
    listing: &'a Listing,
    names: &'a Names,
    facts: Each<Fact>,
    /// `.git` is a directory. Read once, so that each key and `Index::stands`
    /// speak of the same moment.
    git: Option<bool>,
    head: Head,
    /// Of a project that a machine runs, with the repository that Squeal makes there.
    sides: Option<Sides>,
    sums: &'a Sums,
    /// Files on disk that git does not describe.
    beyond: HashSet<PathId>,
}
/// One name of a closure in this pass.
struct Fact {
    segment: Option<Arc<str>>,
    entry: ClosurePath,
    unlisted: bool,
    /// What it adds to a key, and to the view of a walk: only a file whose key
    /// is made needs the text, but then hundreds of others do too.
    encoded: OnceCell<String>,
    seen: OnceCell<Option<String>>,
}
impl Fact {
    fn new(segment: Option<Arc<str>>, entry: ClosurePath, unlisted: bool) -> Self {
        Self {
            segment,
            entry,
            unlisted,
            encoded: OnceCell::new(),
            seen: OnceCell::new(),
        }
    }
}
/// The worktree's own `.git`, or what is said in it: none is a file that the
/// ledger holds.
pub(super) fn of_git(name: &str) -> bool {
    name == GIT_ENTRY_PATH || IN_GIT.contains(&name)
}
/// The TypeScript name of a key's refused observed reads.
const REFUSED_OBSERVED: &str = "squeal-refused-observed/1";
/// See `Observed::marked`. Beside it are the names that the walk did not find.
/// A name adds nothing to a key while it is missing, and neither does a file
/// outside the project. So a run that failed for want of a link had the key of
/// one that has it (032-613).
const MARK: &str = "squeal-outside-git/1";
/// The hash of a directory where an input names a file. No key had it before:
/// a test that found nothing there kept its pass when one appeared (032-609).
const DIRECTORY: &str = "squeal-directory";
/// Before the hash of whatever is at one of `Names::stand_ins`. No key had it
/// before, so no result that does not know what is below the folder answers.
const STAND_IN: &str = "instead";
/// A segment that no path encodes to. It keys a test apart from every saved
/// result: their trees were listed whole.
fn partial() -> String {
    "//partial\0".into()
}

impl Inputs<'_> {
    fn id(&self, p: &str) -> io::Result<PathId> {
        self.ledger
            .paths()
            .lookup(p.as_bytes())
            .ok_or_else(|| invalid(format!("missing path id for {p}")))
    }
    fn walk_path(&self, p: &str) -> io::Result<ClosurePath> {
        if p.ends_with('/') {
            Ok(ClosurePath::Listing(directory(self.ledger, p)?))
        } else if p == GIT_ENTRY_PATH {
            Ok(ClosurePath::Git)
        } else if p == GIT_HEAD_PATH {
            Ok(ClosurePath::Head)
        } else if p == GIT_CONFIG_PATH {
            Ok(ClosurePath::Config)
        } else if p == GIT_COMMIT_PATH {
            Ok(ClosurePath::Commit)
        } else {
            self.id(p).map(ClosurePath::File)
        }
    }
    fn hash(&self, p: &str) -> io::Result<Option<String>> {
        let hash = self.hash_here(p)?;
        Ok(match self.other_there(p) {
            true => hash.map(|h| format!("there:{h}")),
            false => hash,
        })
    }
    /// A machine has a folder `.git` and the branch in a file of its own. Where that
    /// is not so here, what passed there is no result for a worktree that runs its
    /// tests here, nor the other way round (032-1252).
    fn other_there(&self, p: &str) -> bool {
        self.sides.is_some()
            && match p {
                GIT_ENTRY_PATH => self.git == Some(false),
                GIT_HEAD_PATH => !self.head.pointer.is_empty(),
                GIT_COMMIT_PATH => self.head.commit.as_ref().is_some_and(|c| !c.loose),
                _ => false,
            }
    }
    fn hash_here(&self, p: &str) -> io::Result<Option<String>> {
        if p.ends_with('/') {
            return self
                .listing
                .hash(self.ledger, p)
                .map(|h| Some(h.into()))
                .ok_or_else(|| invalid(format!("unknown listing {p}")));
        }
        if p == GIT_HEAD_PATH {
            return Ok(Some(git_head_hash(&self.head.pointer, &self.head.text)));
        }
        if p == GIT_CONFIG_PATH {
            return Ok(Some(self.settings(None).segment));
        }
        if p == GIT_COMMIT_PATH {
            let commit = self.head.commit.as_ref();
            return Ok(Some(commit.map_or_else(
                || git_commit_hash("", false),
                |c| git_commit_hash(&c.id, c.loose),
            )));
        }
        if p == GIT_ENTRY_PATH {
            let directory = self
                .git
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, ".git is missing"))?;
            return Ok(git_entry_hash(Some(if directory {
                GitEntry::Directory
            } else {
                GitEntry::File
            })));
        }
        match self.ledger.hash(self.id(p)?) {
            Content::Present(h) => Ok(Some(h.into())),
            Content::Absent => Ok(None),
            Content::Unknown => Err(invalid(format!("unobserved input {p}"))),
        }
    }
    /// A directory that cannot be listed still keys in a followed tree, whose
    /// results are refused. Elsewhere it stops the attempt, as in `hash`.
    fn segment(&self, p: &str) -> io::Result<Option<String>> {
        if self.unlisted(p) {
            return Ok(Some(ABSENT_LISTING.into()));
        }
        let hash = self.hash(p)?.map(|h| self.placed(p, h));
        let hash = hash.or_else(|| self.stands(p).then(|| DIRECTORY.into()));
        Ok(match self.names.stand_ins.contains(p) {
            true => hash.map(|h| format!("{STAND_IN}:{h}")),
            false => hash,
        })
    }
    /// Stable hashes a file of a nested repository too, but does not see an
    /// edit of it while it runs. So it can have saved a result beside the
    /// content of before, and no key here may be one of stable's (032-880).
    fn placed(&self, p: &str, hash: String) -> String {
        match self.listing.nested(self.ledger, p) {
            true => format!("nested:{hash}"),
            false => hash,
        }
    }
    fn stands(&self, p: &str) -> bool {
        !p.ends_with('/')
            && self
                .ledger
                .paths()
                .lookup(p.as_bytes())
                .is_some_and(|id| self.listing.stands(id))
    }
    fn fact(&self, name: Name) -> io::Result<&Fact> {
        self.facts.get(name, || {
            let p = self.names.text(name);
            if self.names.is_top(name) {
                let names = self.listing.top().names.clone();
                return Ok(Fact::new(names, ClosurePath::Top, false));
            }
            let segment = self.segment(p)?.map(Into::into);
            Ok(Fact::new(segment, self.walk_path(p)?, self.unlisted(p)))
        })
    }
    fn unlisted(&self, p: &str) -> bool {
        p.ends_with('/')
            && self.listing.hash(self.ledger, p).is_none()
            && self.listing.followed(self.ledger, p)
    }
    fn view(&self, name: &str) -> ViewRead {
        if name.ends_with('/') {
            return match self.listing.view(self.ledger, name) {
                ViewRead::Hash(h) => ViewRead::Hash(self.placed(name, h)),
                other => other,
            };
        }
        match self.hash(name) {
            Ok(Some(h)) => ViewRead::Hash(self.placed(name, h)),
            Ok(None) if self.stands(name) => ViewRead::Unknown,
            Ok(None) => ViewRead::Absent,
            Err(_) => ViewRead::Unknown,
        }
    }
    fn view_of(&self, name: Name) -> ViewRead {
        if self.names.is_top(name) {
            return self.listing.top_view();
        }
        self.view(self.names.text(name))
    }
    /// None in a project without a mark.
    fn missing(&self, file: &File<'_>) -> io::Result<Option<Vec<Name>>> {
        let Some(walk) = &file.walk else {
            return Ok(None);
        };
        let mut missing = vec![];
        for &name in &file.paths {
            if self.fact(name)?.segment.is_none() && walk.binary_search(&name).is_ok() {
                missing.push(name);
            }
        }
        Ok(Some(missing))
    }
    fn verify_runtime(&self, source: &DiskInstall, name: &str, created: bool) -> io::Result<bool> {
        if created {
            // Its kind at this instant is evidence for the run, not part of the key.
            return source.regular(name);
        }
        if self.hash(name)?.is_some() {
            self.verify(source, name)?;
            Ok(true)
        } else if source.modified(name)?.is_some() {
            Err(invalid(format!("unsupported runtime entry {name}")))
        } else {
            Ok(false)
        }
    }
    fn file(
        &self,
        source: &DiskInstall,
        file: File<'_>,
        project: &ProjectKey,
        shared: &[PathId],
        dependencies: String,
        imports: Option<super::modules::Graph>,
    ) -> io::Result<FileKey> {
        let text = |name: &Name| self.names.text(*name);
        let test = &file.closure.test_file;
        let settings = self.settings(Some(&test.path));
        let mut inputs = Vec::with_capacity(shared.len() + file.paths.len());
        inputs.extend(shared);
        let mut segments = Vec::<Cow<'_, str>>::with_capacity(file.paths.len() + 1);
        let mut closure = Vec::with_capacity(file.paths.len());
        let mut listings = vec![];
        let mut top = None;
        let mut loose = String::new();
        for (name, hash) in &project.environment.descriptor.files {
            if name.ends_with('/') {
                listings.push((
                    directory(self.ledger, name)?,
                    hash.clone()
                        .ok_or_else(|| invalid("missing environment listing"))?,
                ));
            }
        }
        for name in &file.paths {
            let fact = self.fact(*name)?;
            let segment = match fact.entry {
                ClosurePath::Config => encode_segment(text(name), Some(&settings.segment)).into(),
                _ => {
                    let new = || encode_segment(text(name), fact.segment.as_deref());
                    Cow::Borrowed(fact.encoded.get_or_init(new).as_str())
                }
            };
            let entry = fact.entry.clone();
            match entry {
                ClosurePath::Listing(_) if fact.unlisted => loose.push_str(&segment),
                ClosurePath::Listing(dir) => {
                    listings.push((dir, fact.segment.as_deref().unwrap().into()));
                }
                ClosurePath::File(id) => {
                    inputs.push(id);
                }
                ClosurePath::Git
                | ClosurePath::Head
                | ClosurePath::Config
                | ClosurePath::Commit => loose.push_str(&segment),
                ClosurePath::Top => top = Some((segments.len(), fact.segment.clone())),
            }
            segments.push(segment);
            closure.push(entry);
        }
        for name in &file.aliases {
            inputs.push(self.id(text(name))?);
        }
        if file.partial {
            segments.push(partial().into());
            loose.push_str(&partial());
        }
        let mut paths = file.runtime.keys().cloned().collect::<Vec<_>>();
        sort_utf16(&mut paths);
        let mut missing = vec![];
        let mut unmade = vec![];
        for name in &paths {
            let id = self.id(name)?;
            inputs.push(id);
            let created = file.runtime[name];
            if !self.verify_runtime(source, name, created)? {
                if created {
                    unmade.push(id);
                } else {
                    missing.push(name.clone());
                }
            }
        }
        let mut runtime = runtime_identity(&paths, &missing);
        if !file.refused.is_empty() {
            let mut names = Vec::with_capacity(file.refused.len());
            for (name, watched) in &file.refused {
                names.push(name.as_str());
                if *watched {
                    inputs.push(self.id(name)?);
                }
            }
            runtime = to_string(&array![REFUSED_OBSERVED, names, runtime]);
        }
        if let Some(missing) = self.missing(&file)? {
            let missing: Vec<_> = missing.iter().map(text).collect();
            runtime = to_string(&array![MARK, missing, runtime]);
        }
        let env = &project.environment.hash;
        let keyed = |segments: &[Cow<'_, str>]| {
            let test = TestFile {
                project: &test.project,
                path: &test.path,
            };
            key_from_segments(env, test, segments, &dependencies, &runtime)
        };
        let key = keyed(&segments);
        let top = top.map(|(at, names)| {
            segments.remove(at);
            let names = names.ok_or_else(|| invalid("unknown names of the worktree itself"));
            names.map(|names| (names, keyed(&segments)))
        });
        let (top, bare) = top.transpose()?.unzip();
        let view = if file.partial {
            None
        } else {
            #[cfg(test)]
            VIEWS.set(VIEWS.get() + 1);
            let config = view_line(GIT_CONFIG_PATH, ViewRead::Hash(settings.segment.clone()));
            let lines = file.paths.iter().map(|&name| {
                let fact = self.fact(name).ok()?;
                if fact.entry == ClosurePath::Config {
                    return config.as_deref();
                }
                let new = || view_line(self.names.text(name), self.view_of(name));
                fact.seen.get_or_init(new).as_deref()
            });
            view_of_lines(env, &project.installed, lines)
        };

        // A byte edit cannot add a glob match. Require evidence that the
        // module and every reported directory made it into this walk. The
        // revision guard still checks listing movement, users of changed
        // files and dynamic targets, and refuses all additions and deletions.
        let listed = |name: &String| {
            listings.iter().any(|(dir, _)| match dir {
                None => name.is_empty(),
                Some(id) => self.ledger.paths().resolve(*id) == Some(name.as_bytes()),
            })
        };
        let unproven_globs = file.closure.globs.as_ref().is_some_and(|reports| {
            reports.is_empty()
                || !loose.is_empty()
                || reports.iter().any(|g| {
                    !file.closure.names(&g.path)
                        || g.directories.is_empty()
                        || !g.directories.iter().all(listed)
                })
        });
        Ok(FileKey {
            there: settings.there.clone(),
            git: closure.contains(&ClosurePath::Git),
            head: (closure.contains(&ClosurePath::Head)).then(|| {
                let has = |path| closure.contains(&path);
                let wants = Wants {
                    config: match has(ClosurePath::Config) {
                        false => Settings::None,
                        true => settings.wants,
                    },
                    commit: has(ClosurePath::Commit),
                };
                self.head.of(wants).into()
            }),
            closure: closure.into(),
            key,
            inputs: {
                inputs.sort_unstable();
                inputs.dedup();
                inputs.into()
            },
            dependencies,
            runtime,
            loose,
            listings,
            top,
            bare,
            trees: vec![],
            linked: vec![],
            outside: file.outside,
            imports,
            pack: Default::default(),
            view,
            unproven_globs,
            unmade,
            declared: file
                .declared
                .iter()
                .map(|p| self.id(text(p)))
                .collect::<io::Result<_>>()?,
            excluded: paths
                .iter()
                .map(|p| self.id(p))
                .collect::<io::Result<_>>()?,
            created: paths
                .iter()
                .filter(|p| file.runtime[*p])
                .map(|p| self.id(p))
                .collect::<io::Result<_>>()?,
        })
    }
}

// Project files are appended together, in keying order. Keep that order for
// the lazy graph, but share identical consecutive runtime lookups.
pub(super) struct InstallReplay {
    root: String,
    environment: RunnerPackages,
    runs: Vec<(std::ops::Range<usize>, RunnerPackages)>,
    marker: Option<crate::install::Layout>,
}

fn copy_packages(packages: &RunnerPackages) -> RunnerPackages {
    RunnerPackages {
        imports: packages.imports.clone(),
        builtins: packages.builtins.clone(),
        runner: packages.runner.clone(),
    }
}

fn same_runtime(a: &RunnerPackages, b: &RunnerPackages) -> bool {
    a.builtins == b.builtins
        && a.runner.is_empty()
        && b.runner.is_empty()
        && a.imports.len() == b.imports.len()
        && a.imports
            .iter()
            .zip(&b.imports)
            .all(|(x, y)| x.from == y.from && x.name == y.name)
}

impl InstallReplay {
    fn capture(
        host: &squeal_wire::runner::Environment,
        files: &[File<'_>],
        start: usize,
        disk: &DiskInstall,
    ) -> Option<Self> {
        let mut replay = Self {
            root: host.root.clone().unwrap_or_default(),
            environment: copy_packages(host.packages.as_ref()?),
            runs: Vec::new(),
            marker: None,
        };
        let mut dirs = HashSet::new();
        // The runner's walks share one text for a path, so its address is enough.
        let mut named = IdSet::default();
        for (slot, file) in (start..).zip(files) {
            let packages = file.closure.packages.as_ref()?;
            replay.record(slot, packages)?;
            if packages.builtins.iter().any(|name| name == "module") {
                // The host can report an unnamed installed file as `module`.
                // It need not appear in the list of named package lookups.
                fn parent(p: &str) -> &str {
                    p.rsplit_once('/').map_or("", |(dir, _)| dir)
                }
                dirs.insert(parent(&file.closure.test_file.path));
                for path in &file.closure.paths {
                    if named.insert(path.as_ptr()) {
                        dirs.insert(parent(path));
                    }
                }
                dirs.extend(packages.imports.iter().map(|p| p.from.as_str()));
            }
        }
        if !dirs.is_empty() {
            dirs.insert(&replay.root);
            replay.marker = Some(disk.layout(dirs)?);
        }
        Some(replay)
    }

    fn record(&mut self, slot: usize, packages: &RunnerPackages) -> Option<()> {
        // A newly edited runtime import can register a location that changes
        // a later manifest reader's opacity. Replaying old imports misses it.
        if packages
            .imports
            .iter()
            .chain(&packages.runner)
            .any(|import| import.manifest)
        {
            return None;
        }
        if let Some((range, previous)) = self.runs.last_mut()
            && same_runtime(previous, packages)
        {
            range.end += 1;
        } else {
            self.runs.push((slot..slot + 1, copy_packages(packages)));
        }
        Some(())
    }
}

// The graph borrows its source during discovery. Start counting required
// reads only afterwards: optional lock files and scopes may be absent.
struct ReplaySource {
    disk: DiskInstall,
    scans_complete: Cell<bool>,
}

impl InstallSource for ReplaySource {
    fn read(&self, path: &str) -> io::Result<Option<Vec<u8>>> {
        let result = self.disk.read(path);
        // DiskInstall also reports a vanished file as Ok(None).
        if !matches!(result, Ok(Some(_))) {
            self.scans_complete.set(false);
        }
        result
    }

    fn entries(&self, dir: &str) -> io::Result<Vec<(String, EntryKind)>> {
        self.disk
            .entries(dir)
            .inspect_err(|_| self.scans_complete.set(false))
    }

    fn patch_directory_id(&self, path: &str) -> io::Result<Option<String>> {
        self.disk.patch_directory_id(path)
    }

    fn modified(&self, path: &str) -> io::Result<Option<f64>> {
        self.disk.modified(path)
    }

    fn read_link(&self, path: &str) -> io::Result<String> {
        self.disk.read_link(path)
    }

    fn linked(&self, path: &str, read: &mut ReadLinked<'_>) -> io::Result<()> {
        self.disk.linked(path, read)
    }

    fn folder(&self, dir: &str) -> io::Result<String> {
        self.disk.folder(dir)
    }
}

impl Index {
    /// A matching lock alone proves neither pnpm graph selection nor npm
    /// package transparency. Replay just the installed inputs of `build`.
    pub(crate) fn installs_match(&self, root: &std::path::Path) -> io::Result<bool> {
        let (users, same) = self.replay(root, None, true)?;
        Ok(same && users.is_empty())
    }

    /// The files that no longer have the same packages or cannot be shown to,
    /// by their place in `rows`. Then if every install is the same as a whole.
    /// `of`: as if this linked folder had moved.
    pub(crate) fn users_of_moved(
        &self,
        root: &std::path::Path,
        of: Option<&str>,
    ) -> io::Result<(BTreeSet<usize>, bool)> {
        self.replay(root, of, false)
    }

    fn replay(
        &self,
        root: &std::path::Path,
        of: Option<&str>,
        withdrawal: bool,
    ) -> io::Result<(BTreeSet<usize>, bool)> {
        let (mut users, mut same) = (BTreeSet::from_iter(0..self.rows().len()), true);
        let mut projects = BTreeMap::<_, Vec<_>>::new();
        for (name, project) in &self.projects {
            let Some(replay) = &project.replay else {
                same = false;
                continue;
            };
            // The extra proof is for the revision only. A linked folder
            // moving during a run still counts against all its possible users.
            if !withdrawal && replay.marker.is_some() {
                same = false;
                continue;
            }
            projects
                .entry(&replay.root)
                .or_default()
                .push((name, project, replay));
        }
        // One observation per search root. Sharing the parsed install does
        // not share mutable package lookups, even for the same environment.
        for (dir, group) in projects {
            let source = ReplaySource {
                disk: DiskInstall::new(root)?.apart(of),
                scans_complete: Cell::new(false),
            };
            let deps = installed_dependencies(&source, dir)?;
            for (name, project, replay) in group {
                source.scans_complete.set(true);
                let proven = deps.note.is_none()
                    && project.note.is_none()
                    && replay
                        .marker
                        .as_ref()
                        .is_none_or(|layout| layout.matches(&source.disk));
                let mut keys = deps.project_keys(&replay.environment);
                same &= keys.installed == project.installed;
                let mut kept = vec![];
                if proven
                    && keys.environment == project.environment.descriptor.installed_dependencies
                {
                    for (range, packages) in &replay.runs {
                        let segment = keys.of(Some(packages));
                        kept.extend(range.clone().filter(|&at| {
                            (self.rows().get(at)).is_some_and(|((owner, _), file)| {
                                owner == name && file.dependencies == segment
                            })
                        }));
                    }
                }
                // A failed lazy read can produce the same opaque fallback as a
                // successful scan. Never certify that project's files.
                if source.scans_complete.get() {
                    kept.iter().for_each(|at| _ = users.remove(at));
                }
            }
            drop(deps);
            source.disk.finish()?;
        }
        Ok((users, same))
    }
}

mod build;
pub(super) use build::build;

#[cfg(test)]
mod differential;
