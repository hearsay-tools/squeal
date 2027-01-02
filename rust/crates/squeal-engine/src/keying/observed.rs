//! The monotone observed, startup and per-module glob sets of this registration.
use super::{Directory, Id, Keying, invalid, path};
use crate::{
    listing::Listing,
    paths::{PathId, validate},
    revision::Ledger,
};
use squeal_json::Value;
use squeal_keys::{
    files::{GIT_ENTRY_PATH, GIT_HEAD_PATH},
    js::{compare_utf16, sort_utf16},
};
use squeal_store::repos::TestFileRef;
use squeal_wire::runner::Closure;
use std::{
    collections::{BTreeSet, HashMap, hash_map::Entry},
    io,
};

#[derive(Default)]
pub(super) struct Observed {
    pub startup: HashMap<String, BTreeSet<PathId>>,
    /// The startup files that the ledger has no name for.
    pub startup_outside: HashMap<String, BTreeSet<String>>,
    pub files: HashMap<Id, Reads>,
    pub globs: HashMap<Id, Module>,
    pub expansions: HashMap<Id, Vec<Directory>>,
    /// The project has, or had since the start, a place that git does not
    /// describe (`listing::leads`). Its keys say so: a result from before
    /// 032-880 can rest on a file there that its run did not name. That it had
    /// one counts too, so a repository that a test makes runs all once.
    pub marked: bool,
}

/// Expanded listing markers for one entry of `globListings.<project>`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GlobListings {
    pub project: String,
    pub module: String,
    pub listings: Vec<String>,
}

#[derive(Default)]
pub(super) struct Module {
    dirs: Directories,
    pending: Vec<Directory>,
}

#[derive(Default)]
pub(super) struct Reads {
    pub paths: BTreeSet<PathId>,
    /// Reported names that no path of a worktree can have, such as `../x`.
    pub unnamed: BTreeSet<String>,
    /// Which of `paths` a run loaded. One that is not in `paths` is only kept:
    /// the walk of the run named it, here or in another worktree (032-1347).
    pub modules: BTreeSet<PathId>,
    /// Read or loaded, and written by the test's own process (032-1196).
    pub rewritten: BTreeSet<PathId>,
    /// Modules from outside the worktree, by their real paths (032-880).
    pub outside: BTreeSet<String>,
    pub directories: Directories,
    /// Of a run's report: what it no longer has to hold (`forget.rs`).
    pub forgotten: BTreeSet<PathId>,
    /// Missing names that runs of this worktree asked for.
    pub own: BTreeSet<PathId>,
    /// With many of them: what was in the files that the last run here read.
    pub read: Vec<(PathId, Box<str>)>,
}
/// The folders below each folder that is read with all below it. A search goes
/// over every file, and many tests read the same folder (032-763). For one key
/// step only: the ledger's files must not change meanwhile.
pub(super) struct Folders<'a> {
    listing: &'a Listing,
    found: HashMap<Directory, Vec<Directory>>,
}
impl<'a> Folders<'a> {
    pub fn new(listing: &'a Listing) -> Self {
        Self {
            listing,
            found: HashMap::new(),
        }
    }
    /// With `dir` itself.
    fn below(&mut self, ledger: &mut Ledger, dir: Directory) -> io::Result<&[Directory]> {
        if let Entry::Vacant(new) = self.found.entry(dir) {
            let name = dir.map(|id| path(ledger, id)).transpose()?.unwrap_or("");
            let markers = self.listing.below(ledger, name)?;
            let ids = markers.iter().map(|m| intern_marker(ledger, m));
            new.insert(ids.collect::<io::Result<_>>()?);
        }
        Ok(&self.found[&dir])
    }
}

#[derive(Default)]
pub(super) struct Directories {
    named: BTreeSet<Directory>,
    recursive: BTreeSet<Directory>,
}
impl Directories {
    fn add(
        &mut self,
        ledger: &mut Ledger,
        dirs: &[String],
        recursive: &[String],
        mut added: impl FnMut(Directory),
    ) -> io::Result<()> {
        if recursive.iter().any(|d| !dirs.contains(d)) {
            return Err(invalid("recursive read outside directory observations"));
        }
        for d in dirs {
            let id = if d.is_empty() {
                None
            } else {
                Some(ledger.intern(d.as_bytes())?)
            };
            if self.named.insert(id) {
                added(id);
            }
            if recursive.contains(d) {
                self.recursive.insert(id);
            }
        }
        Ok(())
    }
    pub fn expand(
        &mut self,
        ledger: &mut Ledger,
        folders: &mut Folders<'_>,
        mut added: impl FnMut(Directory),
    ) -> io::Result<()> {
        for &dir in &self.recursive {
            for &id in folders.below(ledger, dir)? {
                if self.named.insert(id) {
                    added(id);
                }
            }
        }
        Ok(())
    }
    /// False if it was there.
    pub fn insert(&mut self, dir: Directory) -> bool {
        self.named.insert(dir)
    }
    pub fn iter(&self) -> impl Iterator<Item = Directory> + '_ {
        self.named.iter().copied()
    }
    /// Those that `other` does not have.
    pub fn beyond<'a>(&'a self, other: &'a Self) -> impl Iterator<Item = &'a Directory> {
        self.named.difference(&other.named)
    }
    pub fn recursive(&self) -> impl Iterator<Item = Directory> + '_ {
        self.recursive.iter().copied()
    }
    pub fn has_top(&self) -> bool {
        self.named.contains(&None)
    }
}
fn rows<'a>(v: &'a Value, name: &str) -> io::Result<&'a [Value]> {
    match v.get(name) {
        None => Ok(&[]),
        Some(v) => v
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| invalid(format!("invalid {name}"))),
    }
}
pub(super) fn strings(v: &Value, name: &str) -> io::Result<Vec<String>> {
    rows(v, name)?
        .iter()
        .map(|s| {
            s.as_str()
                .map(String::from)
                .ok_or_else(|| invalid(format!("invalid {name} path")))
        })
        .collect()
}
impl Keying {
    /// Also accepts seed evidence in the shape of the two report fields.
    /// Reassemble after growth, never bless a new input retrospectively.
    pub fn learn(&mut self, ledger: &mut Ledger, report: &Value) -> io::Result<()> {
        self.invalidate();
        if report.as_object().is_none() {
            return Err(invalid("invalid observations"));
        }
        // Only the seed has them, and the store gets no more while engines run.
        for folder in strings(report, "standIns")? {
            self.names.stand_ins.insert(folder.into());
        }
        for row in rows(report, "environmentObserved")? {
            if row["paths"].as_array().is_none() {
                return Err(invalid("missing startup paths"));
            }
            let project = row["project"]
                .as_str()
                .ok_or_else(|| invalid("missing startup project"))?;
            let set = self.observed.startup.entry(project.into()).or_default();
            for path in strings(row, "paths")? {
                if validate(path.as_bytes()).is_ok() {
                    set.insert(ledger.intern(path.as_bytes())?);
                } else {
                    let outside = &mut self.observed.startup_outside;
                    outside.entry(project.into()).or_default().insert(path);
                }
            }
        }
        for row in rows(report, "observed")? {
            if row["paths"].as_array().is_none() || row["directories"].as_array().is_none() {
                return Err(invalid("missing observed inputs"));
            }
            let file = TestFileRef::from_json(&row["testFile"])
                .ok_or_else(|| invalid("missing observed file"))?;
            if validate(file.path.as_bytes()).is_err() {
                continue; // No worktree has this test file.
            }
            let id = (file.project, ledger.intern(file.path.as_bytes())?);
            let reads = self.observed.files.entry(id).or_default();
            reads.outside.extend(strings(row, "outside")?);
            for field in ["paths", "modules", "direct", "rewritten"] {
                for p in strings(row, field)? {
                    if validate(p.as_bytes()).is_err() {
                        reads.unnamed.insert(p);
                        continue;
                    }
                    let id = ledger.intern(p.as_bytes())?;
                    match field {
                        "modules" | "direct" => reads.modules.insert(id),
                        _ => reads.paths.insert(id),
                    };
                    if field == "rewritten" {
                        reads.rewritten.insert(id);
                    }
                }
            }
            for p in strings(&row["forgotten"], "paths")? {
                if validate(p.as_bytes()).is_ok() {
                    reads.forgotten.insert(ledger.intern(p.as_bytes())?);
                }
            }
            let (mut dirs, mut recursive) =
                (strings(row, "directories")?, strings(row, "recursive")?);
            // No list has the names in `.git`. Who asks for them looks into it.
            let within = |dir: &String| dir != GIT_ENTRY_PATH;
            if !dirs.iter().all(within) {
                dirs.retain(within);
                reads.paths.insert(ledger.intern(GIT_HEAD_PATH.as_bytes())?);
            }
            let named = |d: &String| d.is_empty() || validate(d.as_bytes()).is_ok();
            reads.unnamed.extend(dirs.extract_if(.., |d| !named(d)));
            recursive.retain(|dir| within(dir) && named(dir));
            reads.directories.add(ledger, &dirs, &recursive, |_| {})?;
        }
        Ok(())
    }
}
fn intern_marker(ledger: &mut Ledger, marker: &str) -> io::Result<Directory> {
    if marker == "./" {
        return Ok(None);
    }
    let name = marker
        .strip_suffix('/')
        .ok_or_else(|| invalid("missing listing marker"))?;
    ledger.intern(name.as_bytes()).map(Some)
}

impl Keying {
    /// Restore a union of already expanded markers, not recursive requests or run reads.
    pub fn seed_globs(&mut self, ledger: &mut Ledger, rows: &[GlobListings]) -> io::Result<()> {
        self.invalidate();
        for row in rows {
            let id = (row.project.clone(), ledger.intern(row.module.as_bytes())?);
            let module = self.observed.globs.entry(id).or_default();
            for marker in &row.listings {
                module.dirs.named.insert(intern_marker(ledger, marker)?);
            }
        }
        Ok(())
    }

    /// Local growth since seed or inventory ack. Resolve before leaving this registration.
    pub fn glob_delta(&self, ledger: &Ledger) -> io::Result<Vec<GlobListings>> {
        let mut rows = vec![];
        for ((project, id), module) in &self.observed.globs {
            if module.pending.is_empty() {
                continue;
            }
            let mut listings = module
                .pending
                .iter()
                .map(|&dir| super::marker(ledger, dir))
                .collect::<io::Result<Vec<_>>>()?;
            sort_utf16(&mut listings);
            rows.push(GlobListings {
                project: project.clone(),
                module: path(ledger, *id)?.into(),
                listings,
            });
        }
        rows.sort_by(|a, b| {
            compare_utf16(&a.project, &b.project).then_with(|| compare_utf16(&a.module, &b.module))
        });
        Ok(rows)
    }

    /// The modules whose globs list one of these directories.
    pub(crate) fn globbing(&self, ledger: &Ledger, moved: &[String]) -> io::Result<Vec<String>> {
        let moved: BTreeSet<_> = moved
            .iter()
            .map(|name| super::directory(ledger, name))
            .collect::<io::Result<_>>()?;
        let globs = self.observed.globs.iter();
        let mut modules: Vec<_> = globs
            .filter(|(_, module)| !module.dirs.named.is_disjoint(&moved))
            .map(|((_, id), _)| Ok(path(ledger, *id)?.into()))
            .collect::<io::Result<_>>()?;
        modules.sort_unstable();
        modules.dedup();
        Ok(modules)
    }

    // The inventory ack commits both kinds of listing growth.
    pub(crate) fn ack_globs(&mut self) {
        self.observed.expansions = HashMap::new();
        for module in self.observed.globs.values_mut() {
            module.pending = Vec::new();
        }
    }
}

impl Module {
    pub fn expand(&mut self, ledger: &mut Ledger, folders: &mut Folders<'_>) -> io::Result<()> {
        self.dirs
            .expand(ledger, folders, |id| self.pending.push(id))
    }
    pub fn directories(&self) -> impl Iterator<Item = Directory> + '_ {
        self.dirs.iter()
    }
}

impl Observed {
    pub fn see_globs(
        &mut self,
        ledger: &mut Ledger,
        folders: &mut Folders<'_>,
        closures: &[Closure],
    ) -> io::Result<BTreeSet<Id>> {
        let mut reported = BTreeSet::new();
        for c in closures {
            for g in c.globs.iter().flatten() {
                let id = (
                    c.test_file.project.clone(),
                    ledger.intern(g.path.as_bytes())?,
                );
                reported.insert(id.clone());
                let module = self.globs.entry(id).or_default();
                module
                    .dirs
                    .add(ledger, &g.directories, &g.recursive, |dir| {
                        module.pending.push(dir)
                    })?;
            }
        }
        // Expand each report once, even if its module is absent from this walk.
        for id in &reported {
            self.globs.get_mut(id).unwrap().expand(ledger, folders)?;
        }
        Ok(reported)
    }
}

/// What a merge added to the selected projects.
#[derive(Default)]
pub(crate) struct Growth {
    /// A startup read or a module's listing: an input of any file.
    pub shared: bool,
    /// Reads of these test files, each an input of that file's key alone.
    pub files: Vec<Id>,
    /// The new plain names among them, that no run loaded as a module.
    pub names: super::News,
    /// There is something else than such names.
    pub other: bool,
}
impl Growth {
    pub fn any(&self) -> bool {
        self.shared || !self.files.is_empty()
    }
}

fn grow<T: Ord>(set: &mut BTreeSet<T>, additions: BTreeSet<T>) -> bool {
    let before = set.len();
    set.extend(additions);
    set.len() != before
}

impl Keying {
    /// The caller retires the live selection if the growth reaches it. `led`
    /// says if modules from outside the worktree cost their test its result
    /// (`Leads::why`). Else they are in no key, and are only kept: a run can
    /// load others each time, in the temporary folder (032-1076).
    pub(crate) fn merge_shared(
        &mut self,
        ledger: &mut Ledger,
        selected: impl Fn(&str) -> bool,
        led: impl Fn(&Ledger, &[String]) -> bool,
        report: Option<&Value>,
        globs: &[GlobListings],
    ) -> io::Result<Growth> {
        // Parse with the seed readers on this ledger. A bad last row may intern
        // names, but cannot leave a partial union or retire a live selection.
        let mut incoming = Self::default();
        if let Some(report) = report {
            incoming.learn(ledger, report)?;
        }
        incoming.seed_globs(ledger, globs)?;
        // A later config can select any project. Union every row, but retire
        // only a selection whose project grew (including uncertain membership).
        let mut growth = Growth::default();
        for (project, paths) in incoming.observed.startup {
            let local = selected(&project);
            let held = self.observed.startup.entry(project).or_default();
            growth.shared |= grow(held, paths) && local;
        }
        for (project, paths) in incoming.observed.startup_outside {
            let local = selected(&project);
            let held = self.observed.startup_outside.entry(project).or_default();
            growth.shared |= grow(held, paths) && local;
        }
        for (file, reads) in incoming.observed.files {
            let local = selected(&file.0);
            let held = self.observed.files.entry(file.clone()).or_default();
            held.follow(ledger, file.1, &reads);
            let names: Vec<_> = reads.paths.difference(&held.paths).copied().collect();
            if local {
                self.news.extend(&names);
            }
            held.paths.extend(&names);
            held.rewritten.extend(&reads.rewritten);
            let mut grew = grow(&mut held.unnamed, reads.unnamed);
            // A mark counts from when its file is an input by a run.
            let marked = |p: &PathId| held.modules.contains(p);
            grew |= names.iter().any(marked)
                || (reads.modules.iter()).any(|p| held.paths.contains(p) && !marked(p));
            held.modules.extend(reads.modules);
            let new: Vec<_> = reads.outside.difference(&held.outside).cloned().collect();
            grew |= !new.is_empty() && led(ledger, &new);
            held.outside.extend(new);
            if local {
                let (read, held) = (&reads.directories, &held.directories);
                self.folders.extend(read.named.difference(&held.named));
                let trees = read.recursive.difference(&held.recursive);
                self.trees.extend(trees);
            }
            grew |= grow(&mut held.directories.named, reads.directories.named);
            grew |= grow(&mut held.directories.recursive, reads.directories.recursive);
            if local && (grew || !names.is_empty()) {
                growth.files.push(file.clone());
            }
            growth.other |= grew && local;
            if local && !names.is_empty() {
                growth.names.push((file, names));
            }
        }
        for (id, module) in incoming.observed.globs {
            // Persisted markers aren't local discoveries. Preserve pending deltas.
            let local = selected(&id.0);
            let held = self.observed.globs.entry(id).or_default();
            growth.shared |= grow(&mut held.dirs.named, module.dirs.named) && local;
        }
        Ok(growth)
    }
}
