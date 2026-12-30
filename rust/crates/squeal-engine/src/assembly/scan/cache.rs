//! A completed local scan can supply walks to the very next invalidation
//! of those same sessions. Move the walks, never copy or share a live graph.
use super::*;
use crate::keying::Identity;
use squeal_keys::packages::{PackageImport, RunnerPackages};
use squeal_wire::runner::{Affected, Change, FileImports};
use std::sync::Arc;

pub(in crate::assembly) type Cache = HashMap<usize, Part>;

#[derive(Default)]
pub(in crate::assembly) struct Part {
    pub(super) files: Vec<TestFileRef>,
    environments: Vec<Environment>,
    /// A routed lane can change machines between two listings.
    identities: Vec<Identity>,
    closures: HashMap<TestFileRef, Closure>,
    /// The walks during a pause, when `closures` is empty.
    packed: Option<super::packed::Packed>,
    /// Kept from a scan that an edit ended, so never compared with the
    /// published listing.
    pub(super) moved: bool,
    /// A file came that no list of the runner knows: it can be a test.
    pub(in crate::assembly) unlisted: bool,
    age: Age,
}

impl Part {
    /// These are the walks of the published listing.
    pub(in crate::assembly) fn is_published(&self) -> bool {
        !self.moved
    }
    pub(in crate::assembly) fn forget(&mut self, files: &[TestFileRef]) {
        for file in files {
            self.closures.remove(file);
        }
    }
    /// Without the walks that this worktree has not confirmed.
    pub(super) fn forget_taken(&mut self, unconfirmed: &Unconfirmed) {
        self.closures.retain(|file, _| !unconfirmed.has(file));
    }
    pub(in crate::assembly) fn environments(&self) -> &[Environment] {
        &self.environments
    }
    pub(in crate::assembly) fn walk(&self, file: &TestFileRef) -> Option<&Closure> {
        self.closures.get(file)
    }
}

impl WorktreeEngine {
    pub(in crate::assembly) fn release_scan(&mut self) {
        let scan = std::mem::take(&mut self.scan);
        self.cache.clear();
        self.keep_walks(scan, false);
    }

    /// An edit ended this scan. A walk that names none of the edited files is
    /// still true, so the next scan asks only for the others and for those
    /// this one did not reach. `admit_walks` applies every edit that came after
    /// the walks, and drops them when one of these is more than new bytes in a
    /// file.
    pub(in crate::assembly) fn interrupt_scan(&mut self) {
        let mut scan = std::mem::take(&mut self.scan);
        self.first.keep(&mut scan);
        self.cache.extend(std::mem::take(&mut scan.cache));
        let mut asked = std::mem::take(&mut scan.ahead);
        if let Call::Routed(call) = std::mem::take(&mut scan.call) {
            asked.insert(scan.part, call);
        }
        for (part, call) in asked {
            if matches!(self.hosts.get(part), Some(Host::Routed(r)) if r.native.is_none())
                && let Some(walks) = call.walks()
            {
                self.cache.insert(part, walks);
            }
        }
        self.keep_walks(scan, true);
    }

    /// Another session lists this part from here on.
    pub(in crate::assembly) fn replace_listing(&mut self, part: usize) {
        let parts = [
            &mut self.cache,
            &mut self.scan.cache,
            &mut self.scan.aside,
            self.first.aside(),
        ];
        for part in parts.into_iter().filter_map(|c| c.get_mut(&part)) {
            part.forget_globs();
        }
    }

    fn keep_walks(&mut self, scan: Scan, moved: bool) {
        // What the scan did not reach of a part it had begun.
        for part in scan.parts.values() {
            if let Some(cache) = self.cache.get_mut(&(*part as usize)) {
                cache.environments.clear();
                cache.identities.clear();
                cache.files.clear();
            }
        }
        let new = || Part::read_at(scan.at);
        for env in scan.environments {
            let part = scan.parts[&env.runner.project] as usize;
            if matches!(self.hosts.get(part), Some(Host::Js(_)))
                || matches!(self.hosts.get(part), Some(Host::Routed(r)) if r.native.is_none())
            {
                let cache = self.cache.entry(part).or_insert_with(new);
                cache.environments.push(env);
                cache.moved |= moved;
            }
        }
        for (project, producer) in scan.producers {
            if let Some(cache) = self.cache.get_mut(&(scan.parts[&project] as usize)) {
                cache.identities.push(producer.identity);
            }
        }
        for c in scan.closures {
            let part = scan.parts[&c.test_file.project] as usize;
            if let Some(cache) = self.cache.get_mut(&part) {
                cache.files.push(c.test_file.clone());
                if !scan.incomplete.contains_key(&c.test_file) {
                    cache.keep(c);
                }
            }
        }
        let begun = scan.parts.values().any(|&p| p as usize == scan.part);
        if let Some(cache) = self.cache.get_mut(&scan.part) {
            // Its own list was not compared with the kept one yet (032-701).
            if scan.listed && !begun {
                cache.moved |= scan.files != cache.files;
                cache.files.clear();
            }
            for (file, walk) in scan.window.unread() {
                cache.files.push(file);
                if let Some(c) = walk {
                    cache.keep(c);
                }
            }
            cache.files.extend(scan.files);
        }
    }

    /// The finished tier read inputs its key did not hold. Its files need new
    /// keys, and this run may have extended their walks. Every other walk is
    /// as true as it was for the index published a moment ago, so keep those
    /// instead of listing the whole worktree again (032-525). Any reconcile,
    /// withdrawal or restart before the scan starts takes that back.
    pub(in crate::assembly) fn regrow(&mut self) {
        self.reconcile();
        self.keep_other_walks();
    }

    /// A run ended that its publication cannot judge any more, for example
    /// because an edit was keyed while it ran. That is a reason to list its
    /// own files again, not the thousands beside them (032-550).
    pub(in crate::assembly) fn relist_run(&mut self) {
        self.interrupt_scan();
        self.keep_other_walks();
    }

    fn keep_other_walks(&mut self) {
        let ended = |f: &&Flight| !f.active() && !f.covered;
        for f in self.flights.iter().filter(ended) {
            if let Some(part) = self.cache.get_mut(&f.part) {
                part.forget(&f.extended());
            }
        }
        for &id in &self.grown {
            if let Some(part) = self.cache.get_mut(&self.inventory.part(id)) {
                part.closures.remove(&self.inventory.file(&self.ledger, id));
            }
        }
        self.regrown = true;
    }

    /// A routed tier cannot be verified by comparison alone: its lane answers
    /// for the files and environment again. The end of a run is still no
    /// reason to doubt the walks published before it.
    pub(in crate::assembly) fn can_regrow_routed(&self) -> bool {
        self.state == State::Ready
            && self.published()
            && self.changed.is_empty()
            && self.invalidations.is_empty()
            && !self.withdraw_next
            && self.can_compare_routed_status()
            && self
                .inventory
                .index
                .as_ref()
                .is_some_and(|i| i.fresh(&self.ledger))
    }

    pub(in crate::assembly) fn begin_scan(&mut self) {
        // A reconcile can also end a scan.
        self.interrupt_scan();
        self.walks.unconfirmed.interrupt();
        for f in self.flights.iter_mut() {
            f.covered = !f.active();
            f.waits_again();
        }
        let regrown = std::mem::take(&mut self.regrown);
        let changes = &self.invalidations;
        let mut cache = std::mem::take(&mut self.cache);
        // An edit of the kit has no number, and ends every walk.
        let edit = self.kit.as_deref_mut().and_then(kit::KitTrace::pending);
        if edit.is_some_and(|e| {
            e.external()
                || changes.is_empty()
                || changes.iter().any(|c| c.path != e.path || !incremental(c))
        }) {
            cache.clear();
        }
        self.scan = Scan {
            relist: !regrown,
            ..Default::default()
        };
        self.admit_walks(cache);
    }

    /// The walks that this scan goes on from. One holds as long as the files it
    /// names do, and the pass before this scan compared those. Being asked
    /// again, a run that ended or a pause says nothing against it (032-550). A
    /// new file does if it can lead an import of it elsewhere, and so does one
    /// that nobody announced (`Came`). A file that went or a setting ends every
    /// walk of before it.
    pub(in crate::assembly) fn admit_walks(&mut self, mut cache: Cache) {
        // The edits of an open first part are not told again until it closes.
        let mut at = self.arrivals.moment(!self.first.owes_edits());
        let changes = &self.invalidations;
        let root = Path::new(self.reg.env.root());
        trace(format!("admit {} changes {:?} affected {}", changes.len(), changes.iter().take(4).collect::<Vec<_>>(), self.affected.len()));
        cache.retain(|_, part| {
            part.age.begin(changes, &self.arrivals, at);
            part.unpack();
            // A new file has the runner look anew, so it finds also what nobody
            // announced. A walk that is not made again must hold against that.
            changes.iter().all(incremental)
                || part.outlasts(root, changes, self.arrivals.explained(changes), at)
        });
        // The walks of this scan are kept beside those that it goes on from.
        let times = cache.values().map(|p| p.age.time());
        at.time = times.fold(at.time, i128::min);
        self.arrivals.forget_before(at.time - STEP_NS);
        self.scan.at = at;
        self.scan.cache = cache;
    }
}

pub(in crate::assembly) fn trace(text: String) {
    use std::io::Write;
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    let path = format!("/tmp/came-{}.log", std::process::id());
    let file = std::fs::OpenOptions::new().append(true).create(true).open(path);
    let who = std::thread::current().name().unwrap_or("").to_owned();
    writeln!(file.unwrap(), "{:.3} {who} {text}", at.as_secs_f64()).unwrap();
}

fn names(changes: &[InvalidatedPath]) -> HashSet<&str> {
    changes.iter().map(|c| c.path.as_str()).collect()
}

/// The walk names one of these paths, or is of one.
fn ends(file: &TestFileRef, walk: &Closure, paths: &HashSet<&str>) -> bool {
    paths.contains(file.path.as_str()) || walk.paths.iter().any(|p| paths.contains(&**p))
}

/// The paths to ask a runner's graph about. A touched file is the bytes it
/// was (001-159), so it reaches nothing new.
pub(in crate::assembly) fn edited(changes: &[InvalidatedPath]) -> Vec<String> {
    let edits = changes.iter().filter(|c| c.kind != Change::Touch);
    edits.map(|c| c.path.clone()).collect()
}

pub(in crate::assembly) fn incremental(change: &InvalidatedPath) -> bool {
    matches!(change.kind, Change::Change | Change::Touch) && bytes_alone(&change.path)
}

/// New bytes in it change what it says itself, and no file beside it.
pub(in crate::assembly) fn bytes_alone(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap();
    !path.split('/').any(|p| p == "node_modules")
        && !name.contains(".config.")
        && !name.starts_with("tsconfig")
        && !name.starts_with("jsconfig")
        && !name.starts_with(".env")
        && !matches!(
            name,
            "squeal.config.json"
                | ".pnp.cjs"
                | ".pnp.js"
                | "package.json"
                | "package-lock.json"
                | "npm-shrinkwrap.json"
                | "shrinkwrap-deps.json"
                | "pnpm-workspace.yaml"
                | "pnpm-lock.yaml"
                | "yarn.lock"
                | "bun.lock"
                | "bun.lockb"
                | ".gitignore"
        )
}

/// What a runner would answer for these edits, from the walks of all its files.
/// It can read the whole repository to say the same, in one call that nothing
/// ends (032-959). None if a walk does not name its imports.
pub(in crate::assembly) fn reach<'a>(
    walks: impl Iterator<Item = &'a Closure>,
    environments: &[Environment],
    edits: &[String],
) -> Option<Affected> {
    let edits: HashSet<_> = edits.iter().map(String::as_str).collect();
    let names = |paths: &[Arc<str>]| paths.iter().any(|p| edits.contains(&**p));
    // A project's settings and setup files reach each of its tests.
    let moved = environments.iter().filter(|e| {
        let mut files = e.runner.files.iter().chain(&e.optional_files);
        files.any(|p| edits.contains(p.as_str()))
    });
    let moved: HashSet<_> = moved.map(|e| e.runner.project.as_str()).collect();
    let mut found = Affected::default();
    for walk in walks {
        let imports = walk.imports.as_ref()?;
        let file = &walk.test_file;
        let own = edits.contains(file.path.as_str());
        let hop = |i: &Arc<FileImports>| {
            *i.path == *file.path && (names(&i.static_paths) || names(&i.dynamic))
        };
        if own || imports.iter().any(hop) {
            found.direct.push(file.clone());
        } else if names(&walk.paths) || moved.contains(file.project.as_str()) {
            found.transitive.push(file.clone());
        }
    }
    Some(found)
}

impl Part {
    pub(in crate::assembly) fn new(
        files: Vec<TestFileRef>,
        projects: Vec<(Environment, Identity)>,
        walks: Vec<Closure>,
        known: Option<Self>,
        at: Moment,
    ) -> Self {
        let (environments, identities) = projects.into_iter().unzip();
        let age = known.as_ref().map(|k| k.age.joined(at));
        let mut part = Self {
            files,
            environments,
            identities,
            closures: known.map(|k| k.closures).unwrap_or_default(),
            packed: None,
            moved: true,
            unlisted: false,
            age: age.unwrap_or_else(|| Age::of(at)),
        };
        for c in walks {
            part.keep(c);
        }
        part
    }

    /// The next answers come from another session. It expands every glob anew,
    /// and can find what this engine was never told: no listing covers a
    /// folder that no file here names (032-559).
    fn forget_globs(&mut self) {
        self.closures.retain(|_, c| c.globs.is_none());
    }

    /// Nothing reads a walk until the next scan begins, in new sessions.
    pub(in crate::assembly) fn pack(&mut self) {
        self.forget_globs();
        let walks = std::mem::take(&mut self.closures);
        self.packed = Some(super::packed::Packed::new(walks.into_values()));
    }

    /// How many tests it knows, listed or walked.
    pub(in crate::assembly) fn size(&self) -> usize {
        self.files.len().max(self.closures.len())
    }

    /// Without walks yet, for those that a scan of this number makes.
    pub(super) fn read_at(at: Moment) -> Self {
        Self {
            age: Age::of(at),
            ..Self::default()
        }
    }

    fn newer(&self, changes: &[InvalidatedPath]) -> Vec<InvalidatedPath> {
        self.age.newer(changes)
    }

    /// How many walks these edits leave. A moved folder ends none: only tests
    /// that list it have it in their keys. The walks that a file that comes or
    /// goes, or a setting, can lead elsewhere are gone already (`admit_walks`).
    pub(in crate::assembly) fn holds(&self, changes: &[InvalidatedPath]) -> usize {
        let newer = self.newer(changes);
        let paths = names(&newer);
        if self.settings_moved(&paths) {
            return 0;
        }
        let left = self.closures.iter().filter(|(f, c)| !ends(f, c, &paths));
        left.count()
    }

    /// A setup file or a setting that every walk of this part depends on.
    fn settings_moved(&self, paths: &HashSet<&str>) -> bool {
        let mut files = self.environments.iter().flat_map(|e| &e.runner.files);
        files.any(|p| paths.contains(p.as_str()))
    }

    /// Drops the walks that a file which came after them can lead elsewhere.
    /// False: nobody can tell which.
    fn outlasts(
        &mut self,
        root: &Path,
        changes: &[InvalidatedPath],
        explained: HashSet<String>,
        now: Moment,
    ) -> bool {
        let (newer, since) = (self.newer(changes), self.age.time() - STEP_NS);
        let (began, had) = (std::time::Instant::now(), self.closures.len());
        let ended = Came::of(root, &newer, since, explained)
            .and_then(|mut came| came.ends(self.closures.values(), &self.environments));
        trace(format!("came {had} walks {} ended {:?} in {:?}, newer {:?}", self.files.len(), ended.as_ref().map(|e| (e.len(), e.iter().take(3).map(|f| f.path.to_string()).collect::<Vec<_>>())), began.elapsed(), newer.iter().take(4).collect::<Vec<_>>()));
        let Some(ended) = ended else {
            return false;
        };
        self.closures.retain(|file, _| !ended.contains(file));
        self.age.stands_at(now);
        self.moved = true;
        self.unlisted = true;
        true
    }

    fn unpack(&mut self) {
        for c in self.packed.take().into_iter().flat_map(|p| p.open()) {
            self.closures.insert(c.test_file.clone(), c);
        }
    }

    /// Whether an edit can be judged by the paths of this walk alone. A glob
    /// names what it found, and `observe` names its module when an entry of a
    /// folder it lists comes or goes.
    pub(super) fn keep(&mut self, c: Closure) {
        if c.imports.is_some() {
            self.closures.insert(c.test_file.clone(), c);
        }
    }

    pub(in crate::assembly) fn invalidate(
        &mut self,
        changes: &[InvalidatedPath],
        affected: &Affected,
    ) {
        let paths = names(changes);
        let files: HashSet<_> = affected.direct.iter().chain(&affected.transitive).collect();
        self.closures
            .retain(|file, c| !files.contains(file) && !ends(file, c, &paths));
        if self.settings_moved(&paths) {
            self.closures.clear();
        }
    }

    /// Its listing was done: every file has a walk.
    pub(in crate::assembly) fn is_walked(&self) -> bool {
        !self.files.is_empty() && self.files.iter().all(|f| self.closures.contains_key(f))
    }

    /// Drops the walks that the edits after them can have changed. Some says
    /// what all of the edits reach. A part whose listing was not done cannot say
    /// that, nor can one made after a file went; the listing says it when it is
    /// done (`reach`).
    pub(in crate::assembly) fn reached(&mut self, changes: &[InvalidatedPath]) -> Option<Affected> {
        let walks = || self.files.iter().map(|f| &self.closures[f]);
        let reach = |changes: &[InvalidatedPath]| {
            let walked = self.is_walked() && changes.iter().all(incremental);
            walked.then(|| reach(walks(), &self.environments, &edited(changes)))?
        };
        let newer = self.newer(changes);
        let (known, ended) = (reach(changes), reach(&newer));
        self.invalidate(&newer, &ended.unwrap_or_default());
        self.age.applied();
        known
    }

    pub(in crate::assembly) fn matches(&self, envs: &[Environment]) -> bool {
        self.environments.len() == envs.len()
            && self
                .environments
                .iter()
                .zip(envs)
                .all(|(a, b)| same_environment(a, b))
    }

    pub(in crate::assembly) fn matches_routed(&self, now: &[(Environment, Identity)]) -> bool {
        self.environments.len() == now.len()
            && self.identities.len() == now.len()
            && self
                .environments
                .iter()
                .zip(&self.identities)
                .zip(now)
                .all(|((env, id), (e, i))| id == i && same_environment(env, e))
    }

    pub(in crate::assembly) fn lists(&self, files: &[TestFileRef]) -> bool {
        !self.moved && self.files == files
    }

    pub(in crate::assembly) fn take(&mut self, file: &TestFileRef) -> Option<Closure> {
        self.closures.remove(file)
    }
}

// The protocol types are observations, not key hashes. Compare every field,
// including the walks and package lookups omitted from runner descriptors.
pub(in crate::assembly) fn same_environment(a: &Environment, b: &Environment) -> bool {
    let (x, y) = (&a.runner, &b.runner);
    x.project == y.project
        && x.runner_name == y.runner_name
        && x.runner_version == y.runner_version
        && x.adapter_version == y.adapter_version
        && x.resolved_config == y.resolved_config
        && x.files == y.files
        && a.root == b.root
        && a.roots == b.roots
        && a.observed_loads == b.observed_loads
        && a.filters_from == b.filters_from
        && a.optional_files == b.optional_files
        && a.elsewhere == b.elsewhere
        && same_packages(a.packages.as_ref(), b.packages.as_ref())
        && same_imports(a.imports.as_deref(), b.imports.as_deref())
}

fn same_packages(a: Option<&RunnerPackages>, b: Option<&RunnerPackages>) -> bool {
    fn same(a: &[PackageImport], b: &[PackageImport]) -> bool {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(x, y)| x.from == y.from && x.name == y.name && x.manifest == y.manifest)
    }
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.builtins == b.builtins && same(&a.imports, &b.imports) && same(&a.runner, &b.runner)
        }
        _ => false,
    }
}
type Named<'a> = (&'a str, &'a str, &'a [Arc<str>], &'a [Arc<str>]);
fn sorted(list: &[Arc<FileImports>]) -> Vec<Named<'_>> {
    let mut list: Vec<_> = list
        .iter()
        .map(|i| (&*i.path, &*i.sha1, &*i.static_paths, &*i.dynamic))
        .collect();
    list.sort_unstable();
    list
}
/// In any order: the runner walks the files side by side, so two listings of
/// the same files can name them in two orders (032-926).
fn same_imports(a: Option<&[Arc<FileImports>]>, b: Option<&[Arc<FileImports>]>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => sorted(a) == sorted(b),
        _ => false,
    }
}

#[test]
fn imports_named_in_another_order_are_the_same() {
    let file = |path: &str, sha1: &str, to: &[&str]| {
        Arc::new(FileImports {
            path: path.into(),
            sha1: sha1.into(),
            static_paths: to.iter().map(|p| (*p).into()).collect(),
            dynamic: vec![],
        })
    };
    let same = |a: &[Arc<FileImports>], b: &[Arc<FileImports>]| same_imports(Some(a), Some(b));
    let (setup, lib) = (file("setup.ts", "1", &["lib.ts"]), file("lib.ts", "2", &[]));
    let was = [setup.clone(), lib.clone()];
    assert!(same(&was, &[lib.clone(), setup.clone()]));
    for other in [
        vec![lib.clone(), file("setup.ts", "3", &["lib.ts"])],
        vec![lib.clone(), file("setup.ts", "1", &["other.ts"])],
        vec![lib.clone(), lib.clone()],
        vec![setup],
        vec![],
    ] {
        assert!(!same(&was, &other), "{other:?}");
    }
    assert!(!same_imports(Some(&was), None));
}
