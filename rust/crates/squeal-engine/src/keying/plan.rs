//! One attempt's transient paths, never kept in a running selection.
use super::{Directory, Observation, Producer, invalid, observed::Observed, path, policy::Policy};
use crate::{
    listing::Listing,
    paths::validate,
    revision::{Content, Ledger},
};
use squeal_keys::{environment::RunnerEnvironment, js::sort_utf16};
use squeal_wire::runner::{Closure, Environment, FileImports};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    io,
};

pub(super) struct Plan<'a> {
    pub policy: Policy<'a>,
    pub projects: BTreeMap<String, Project<'a>>,
    /// Listings that an environment, a walk or a rule names. The other ones
    /// only a run has read.
    pub named: HashSet<String>,
}
pub(super) struct Project<'a> {
    pub source: &'a Environment,
    pub producer: &'a Producer,
    pub runner: RunnerEnvironment,
    pub locks: Vec<String>,
    pub files: Vec<File<'a>>,
}
pub(super) struct File<'a> {
    pub closure: &'a Closure,
    pub paths: Vec<String>,
    pub declared: Vec<String>,
    pub runtime: BTreeMap<String, bool>,
    /// Observed reads that no closure can hold, which its key names instead
    /// (the TypeScript `RefusedObserved`). The second value is true for one
    /// that is watched under its literal name, and false for one that cannot
    /// be in the worktree or that a run may not count on.
    pub refused: Vec<(String, bool)>,
    /// Roots its runs read recursively, to follow on disk.
    pub trees: Vec<Directory>,
    /// One of them was not listed whole, or a read has no proof.
    pub partial: bool,
}

// Watch potential replacements as well as today's lock, including nearer
// workspaces. Only installed_dependencies chooses and encodes the install.
fn locks(mut root: &str) -> io::Result<Vec<String>> {
    let mut names = vec![];
    if !root.is_empty() {
        validate(root.as_bytes())?;
    }
    loop {
        let prefix = if root.is_empty() {
            String::new()
        } else {
            format!("{root}/")
        };
        for lock in [
            "node_modules/.package-lock.json",
            "node_modules/.yarn-state.yml",
            ".pnp.cjs",
            ".pnp.js",
            "node_modules/.yarn-integrity",
            "node_modules/.pnpm/lock.yaml",
            ".rush/temp/shrinkwrap-deps.json",
            "bun.lock",
            "bun.lockb",
        ] {
            names.push(format!("{prefix}{lock}"));
        }
        if root.is_empty() {
            return Ok(names);
        }
        root = root.rsplit_once('/').map_or("", |(base, _)| base);
    }
}

fn normal(name: &str) -> io::Result<String> {
    let name = name.replace('\\', "/");
    if name.starts_with('/') || name.as_bytes().get(1..3) == Some(b":/") || name.contains('\0') {
        return Err(invalid(format!("invalid input {name:?}")));
    }
    let mut parts = vec![];
    for part in name.split('/') {
        match part {
            "" | "." => (),
            ".." => {
                parts
                    .pop()
                    .ok_or_else(|| invalid(format!("escaping input {name}")))?;
            }
            _ => parts.push(part),
        }
    }
    let path = parts.join("/");
    if name.ends_with('/') {
        return Ok(if path.is_empty() {
            "./".into()
        } else {
            format!("{path}/")
        });
    }
    if path.is_empty() {
        return Err(invalid("empty closure input"));
    }
    Ok(path)
}

// Edge targets and project roots are graph metadata, not extra segments.
fn intern_targets(ledger: &mut Ledger, imports: &Option<Vec<FileImports>>) -> io::Result<()> {
    for i in imports.iter().flatten() {
        for p in i.static_paths.iter().chain(&i.dynamic) {
            ledger.intern(p.as_bytes())?;
        }
    }
    Ok(())
}
fn listings<'a>(to: &mut HashSet<String>, names: impl IntoIterator<Item = &'a String>) {
    for name in names {
        if name.ends_with('/') && !to.contains(name) {
            to.insert(name.clone());
        }
    }
}
fn import_names(imports: &Option<Vec<FileImports>>) -> impl Iterator<Item = &str> {
    imports.iter().flatten().map(|i| i.path.as_str())
}
impl<'a> Plan<'a> {
    pub fn new(
        ledger: &mut Ledger,
        listing: &Listing,
        read: &Observation<'a>,
        observed: &mut Observed,
    ) -> io::Result<Self> {
        let mut producers = read.bindings(listing.root())?;
        let policy = Policy::read(read, listing)?;
        let mut projects = BTreeMap::new();
        for source in read.environments {
            let name = source.runner.project.as_str();
            let producer = producers
                .remove(name)
                .ok_or_else(|| invalid(format!("missing or reused producer for {name}")))?;
            producer.identity.check(&source.runner.runner_name)?;
            intern_targets(ledger, &source.imports)?;
            for name in source.roots.iter().flatten() {
                ledger.intern(name.as_bytes())?;
            }
            let mut runner = source.runner.clone();
            // WorktreeKeys.#withStartup preserves duplicates only when startup is empty.
            if let Some(startup) = observed.startup.get(&runner.project)
                && !startup.is_empty()
            {
                let mut extra = startup
                    .iter()
                    .map(|&id| path(ledger, id))
                    .collect::<io::Result<Vec<_>>>()?;
                sort_utf16(&mut extra);
                let mut seen = HashSet::new();
                runner.files = source
                    .runner
                    .files
                    .iter()
                    .map(String::as_str)
                    .chain(extra)
                    .filter(|&p| seen.insert(p))
                    .map(str::to_owned)
                    .collect();
            }
            let locks = if producer.identity.native_install.is_some() {
                vec![]
            } else {
                locks(source.root.as_deref().unwrap_or(""))?
            };
            projects.insert(
                runner.project.clone(),
                Project {
                    source,
                    producer,
                    runner,
                    locks,
                    files: vec![],
                },
            );
        }
        if let Some((name, _)) = producers.first_key_value() {
            return Err(invalid(format!("no environment for producer {name}")));
        }
        let mut expanded = observed.see_globs(ledger, listing, read.closures)?;
        let mut named = HashSet::new();
        for project in projects.values() {
            listings(&mut named, &project.runner.files);
        }
        for closure in read.closures {
            intern_targets(ledger, &closure.imports)?;
            let file = &closure.test_file;
            let project = projects
                .get_mut(&file.project)
                .ok_or_else(|| invalid(format!("no environment for {}", file.project)))?;
            let test = ledger.intern(file.path.as_bytes())?;
            let mut names = BTreeSet::from([file.path.clone()]);
            for name in &closure.paths {
                names.insert(normal(name)?);
            }
            let runtime = policy.runtime(file);
            let reader = (file.project.clone(), test);
            let held = observed.files.get_mut(&reader);
            for p in runtime.keys() {
                let protected = names.contains(p)
                    || project.runner.files.contains(p)
                    || p == "squeal.config.json"
                    || p.rsplit('/').next() == Some("package.json")
                    || policy
                        .rules
                        .iter()
                        .any(|rule| rule.applies(&file.path) && rule.matches(p));
                let loaded = ledger.paths().lookup(p.as_bytes()).is_some_and(|id| {
                    held.as_ref().is_some_and(|r| {
                        r.modules.contains(&id)
                            || (project.source.observed_loads && r.paths.contains(&id))
                    })
                });
                if protected || loaded {
                    return Err(invalid(format!("runtime input conflict for {file:?}: {p}")));
                }
            }
            let mut trees = vec![];
            let mut refused = vec![];
            let mut extra = vec![];
            for p in &names {
                let Some(module) = ledger.paths().lookup(p.as_bytes()) else {
                    continue;
                };
                let id = (file.project.clone(), module);
                if let Some(glob) = observed.globs.get_mut(&id) {
                    if expanded.insert(id) {
                        glob.expand(ledger, listing)?;
                    }
                    extra.extend(glob.markers(ledger)?);
                }
            }
            listings(&mut named, names.iter().chain(&extra));
            if (policy.observe || project.source.observed_loads)
                && let Some(reads) = held
            {
                for &id in &reads.paths {
                    let name = path(ledger, id)?;
                    if !normal(name).is_ok_and(|n| n == name) {
                        refused.push(name.to_owned());
                    } else if !runtime.contains_key(name) {
                        extra.push(name.to_owned());
                    }
                }
                refused.extend(reads.unnamed.iter().cloned());
                sort_utf16(&mut refused);
                let mut added = vec![];
                let expanded = reads
                    .directories
                    .expand(ledger, listing, |id| added.push(id));
                // Keep additions even if expanding a later root failed: they are already named.
                if !added.is_empty() {
                    observed.expansions.entry(reader).or_default().extend(added);
                }
                expanded?;
                extra.extend(reads.directories.markers(ledger)?);
                // Only while they are on disk: neither kept nor shared, or
                // each scratch directory ever seen would re-key the test.
                trees = reads.directories.recursive().collect();
                for &dir in &trees {
                    extra.extend(listing.reached(ledger, dir)?);
                }
            }
            names.extend(extra);
            let declared = policy
                .declared(&file.path)
                .map(str::to_owned)
                .collect::<Vec<_>>();
            listings(&mut named, &declared);
            names.extend(declared.iter().cloned());
            let mut paths: Vec<_> = names
                .into_iter()
                .filter(|p| {
                    p.ends_with('/')
                        || !(p.starts_with("node_modules/") || p.contains("/node_modules/"))
                })
                .collect();
            sort_utf16(&mut paths);
            project.files.push(File {
                closure,
                paths,
                declared,
                runtime,
                refused: refused
                    .into_iter()
                    .map(|p| (validate(p.as_bytes()).is_ok(), p))
                    .map(|(watched, p)| (p, watched))
                    .collect(),
                partial: trees.iter().any(|&dir| !listing.whole(dir)),
                trees,
            });
        }
        Ok(Self {
            projects,
            policy,
            named,
        })
    }
    pub fn inputs(&self) -> impl Iterator<Item = &str> {
        self.projects.values().flat_map(Project::inputs)
    }
    pub fn trees(&self) -> impl Iterator<Item = Directory> {
        self.projects
            .values()
            .flat_map(|p| p.files.iter().flat_map(|f| f.trees.iter().copied()))
    }
}

impl File<'_> {
    /// The walk, or the project, needs this input: only a run read the others.
    fn needs(&self, name: &str) -> bool {
        self.closure.test_file.path == name
            || self.declared.iter().any(|p| p == name)
            || (self.closure.paths.iter()).any(|p| normal(p).is_ok_and(|p| p == name))
    }
}

impl Project<'_> {
    /// Leave out each read in `unproved`, and each file that has the literal
    /// name of a refused one. Neither is known to stay as it is, so no result
    /// of its test counts (`File::partial`). Another unproved input is an error.
    pub fn withhold(&mut self, ledger: &Ledger, unproved: &HashSet<String>) -> io::Result<()> {
        for file in &mut self.files {
            for (name, watched) in file.refused.iter_mut().filter(|(_, watched)| *watched) {
                let id = ledger.paths().lookup(name.as_bytes());
                *watched = id.is_some_and(|id| ledger.hash(id) == Content::Absent);
                file.partial |= !*watched;
            }
            if file.paths.iter().any(|p| unproved.contains(p)) {
                let mut paths = std::mem::take(&mut file.paths);
                paths.retain(|p| !unproved.contains(p) || file.needs(p));
                file.paths = paths;
                file.partial = true;
            }
        }
        match self.inputs().find(|p| unproved.contains(*p)) {
            Some(p) => Err(invalid(format!("unproved input {p}"))),
            None => Ok(()),
        }
    }
    pub fn inputs(&self) -> impl Iterator<Item = &str> {
        self.runner
            .files
            .iter()
            .chain(&self.locks)
            .map(String::as_str)
            .chain(import_names(&self.source.imports))
            .chain(self.files.iter().flat_map(|f| {
                f.paths
                    .iter()
                    .chain(f.runtime.keys())
                    .chain(f.refused.iter().filter(|r| r.1).map(|r| &r.0))
                    .map(String::as_str)
                    .chain(import_names(&f.closure.imports))
            }))
    }
}
