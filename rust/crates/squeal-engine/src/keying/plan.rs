//! One attempt's transient paths, never kept in a running selection.
use super::{
    Directory, Imports, Observation, Producer,
    ids::IdMap,
    instead::Instead,
    invalid,
    linked::{Input, Linked},
    modules::{First, Graph, Known, Modules},
    names::{Marks, Name, Names, nameable, normal},
    observed::{Folders, Observed},
    path,
    policy::{Policy, Selection},
    reads::Memo,
};
use crate::{
    install::Boundary,
    listing::{Listing, Loaded},
    paths::{PathId, validate},
    revision::{Content, Ledger},
};
use squeal_keys::{environment::RunnerEnvironment, js::sort_utf16};
use squeal_wire::runner::{Closure, Environment};
use std::sync::Arc;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io,
};

pub(super) struct Plan<'a> {
    pub policy: Policy<'a>,
    pub projects: BTreeMap<String, Project<'a>>,
    /// Listings that an environment or a walk names, so not those that only a
    /// glob, a rule or a run does.
    pub answered: Marks,
}
pub(super) struct Project<'a> {
    pub source: &'a Environment,
    pub producer: &'a Producer,
    /// Without the `optional_files`: `build` adds those that are there.
    pub runner: RunnerEnvironment,
    /// Files of the runner that are not in the worktree, by their relative
    /// name: a preload that `NODE_OPTIONS` has by an absolute path (032-1248).
    pub outside: Vec<String>,
    pub locks: Vec<String>,
    pub imports: Option<Vec<Arc<Imports>>>,
    /// The inputs that are not paths of one file, each once.
    shared: Vec<Name>,
    /// The first input of the whole project in a folder that nobody here may open.
    closed: Option<String>,
    pub files: Vec<File<'a>>,
}
pub(super) struct File<'a> {
    pub closure: &'a Closure,
    pub paths: Vec<Name>,
    pub declared: Vec<Name>,
    /// What its runs loaded as a module, by a name that no walk could know.
    loaded: Vec<Name>,
    pub imports: Option<Graph>,
    /// The modules in `imports` that no file of the project had before it.
    pub first: First<'a>,
    pub runtime: BTreeMap<String, bool>,
    pub conflicts: Vec<(String, &'static str)>,
    /// Observed reads that no closure can hold, which its key names instead
    /// (the TypeScript `RefusedObserved`). The second value is true for one
    /// that is watched under its literal name, and false for one that cannot
    /// be in the worktree or that a run may not count on.
    pub refused: Vec<(String, bool)>,
    /// Names behind a link, which `paths` has by their real place (`linked.rs`).
    /// A run reports them, so they are inputs, but no part of the key.
    pub aliases: Vec<Name>,
    /// With `Observed::marked`, what its walk names, in the order of `Name`.
    pub walk: Option<Vec<Name>>,
    /// Roots its runs read recursively, to follow on disk.
    pub trees: Vec<Directory>,
    /// One of them was not listed whole, or a read has no proof.
    pub partial: bool,
    /// The listings that are left out of `paths`, for nobody can prove them.
    pub unlisted: Vec<Name>,
    /// Why it can keep no result: an input is in a place that git does not
    /// describe (032-767), or `inputs` name too many (032-717).
    pub outside: Option<String>,
    /// `Loaded::Strange`, until `File::follow`.
    strange: Vec<String>,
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

impl<'a> Plan<'a> {
    pub fn new(
        ledger: &mut Ledger,
        listing: &Listing,
        read: &Observation<'a>,
        observed: &mut Observed,
        table: &mut Names,
        selection: &mut Selection,
        (modules, memo): (&mut Modules, &Memo),
    ) -> io::Result<Self> {
        let mut rows = modules.rows();
        let mut producers = read.bindings(listing.root())?;
        let mut policy = Policy::read(read, listing, selection)?;
        let mut projects = BTreeMap::new();
        for source in read.environments {
            let name = source.runner.project.as_str();
            let producer = producers
                .remove(name)
                .ok_or_else(|| invalid(format!("missing or reused producer for {name}")))?;
            producer.identity.check(&source.runner.runner_name)?;
            let imports = rows.graph(ledger, &source.imports, None, &mut Known::default())?;
            for name in source.roots.iter().flatten().filter(|name| nameable(name)) {
                ledger.intern(name.as_bytes())?;
            }
            let mut runner = source.runner.clone();
            (runner.files).retain(|file| !source.optional_files.contains(file));
            let outside = runner.files.extract_if(.., |f| !nameable(f));
            let more = source
                .optional_files
                .iter()
                .filter(|f| !nameable(f))
                .cloned();
            let mut outside: Vec<_> = outside.chain(more).collect();
            let started = observed.startup_outside.get(&runner.project);
            outside.extend(started.into_iter().flatten().cloned());
            outside.sort_unstable();
            outside.dedup();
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
                runner.files = runner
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
                    outside,
                    locks,
                    imports: imports.0.map(|rows| rows.to_vec()),
                    shared: vec![],
                    closed: None,
                    files: vec![],
                },
            );
        }
        if let Some((name, _)) = producers.first_key_value() {
            return Err(invalid(format!("no environment for producer {name}")));
        }
        let mut folders = Folders::new(listing);
        let mut expanded = observed.see_globs(ledger, &mut folders, read.closures)?;
        // The module of each glob, by the name that a closure has for it.
        let mut globs = HashMap::<String, Vec<(Name, PathId)>>::new();
        for (project, module) in observed.globs.keys() {
            let name = table.of(ledger, *module)?.0;
            globs
                .entry(project.clone())
                .or_default()
                .push((name, *module));
        }
        let selected = policy.names(|name| table.add(name))?;
        let mut answered = table.marks();
        let mut seen = HashMap::<String, (Marks, Known)>::new();
        for (name, project) in &mut projects {
            let new = || (table.marks(), Known::default());
            let (seen, _) = seen.entry(name.clone()).or_insert_with(new);
            for name in &project.runner.files {
                let name = table.add(name)?;
                if table.listing(name) {
                    answered.insert(name);
                }
            }
            let files = project.runner.files.iter().chain(&project.locks);
            let files = files.chain(&project.source.optional_files);
            let closed = listing.closed(ledger, files.clone().map(String::as_str));
            project.closed = closed.map(str::to_owned);
            for name in files.filter(|name| nameable(name)) {
                share(seen, &mut project.shared, table.add(name)?);
            }
            for i in project.imports.iter().flatten() {
                share(seen, &mut project.shared, table.of(ledger, i.path)?.0);
            }
        }
        let leads = std::cell::OnceCell::new();
        let see = || listing.leads(ledger);
        let mut instead = Instead::new(leads.get_or_init(see));
        let mut linked = Linked::new(leads.get_or_init(see));
        observed.marked |= leads.get_or_init(see).any();
        let (stands_in, leads_on) = (instead.any(listing), linked.any());
        let mut mine = table.mine();
        // By the address of the runner's text, which its walks share.
        let mut reported = IdMap::<*const u8, Name>::default();
        for closure in read.closures {
            let file = &closure.test_file;
            let known = seen.get_mut(&file.project).map(|seen| &mut seen.1);
            let (imports, first) = rows.graph(
                ledger,
                &closure.imports,
                memo.graph(file),
                known.unwrap_or(&mut Known::default()),
            )?;
            let project = projects
                .get_mut(&file.project)
                .ok_or_else(|| invalid(format!("no environment for {}", file.project)))?;
            let test = ledger.intern(file.path.as_bytes())?;
            let path = table.add(&file.path)?;
            let applicable = policy.applicable(path, table, selection);
            // Each name once, in the order in which they come.
            mine.next();
            mine.insert(path);
            let mut names = Vec::with_capacity(1 + closure.paths.len());
            names.push(path);
            let mut behind = None;
            for text in &closure.paths {
                let name = match reported.get(&text.as_ptr()) {
                    Some(&name) => name,
                    None => {
                        let Ok(name) = table.reported(text) else {
                            let why =
                                || format!("it imports {text:?}, which is no file of the worktree");
                            behind.get_or_insert_with(why);
                            continue;
                        };
                        reported.insert(text.as_ptr(), name);
                        name
                    }
                };
                if mine.insert(name) {
                    names.push(name);
                }
                if leads_on && let Input::Outside(why) = linked.of(table, name)? {
                    behind.get_or_insert_with(|| why.clone());
                }
            }
            if stands_in {
                for i in 0..names.len() {
                    for &name in instead.of(ledger, listing, table, names[i])? {
                        if mine.insert(name) {
                            names.push(name);
                        }
                    }
                }
            }
            let walk = observed.marked.then(|| {
                let mut walk = names.clone();
                walk.sort_unstable();
                walk
            });
            let mut runtime = policy.runtime(file);
            let reader = (file.project.clone(), test);
            let held = observed.files.get_mut(&reader);
            let mut conflicts = vec![];
            // Protection wins over just this exclusion, not over the listing.
            runtime.retain(|p, _| {
                let loaded = ledger.paths().lookup(p.as_bytes()).is_some_and(|id| {
                    held.as_ref().is_some_and(|r| {
                        r.paths.contains(&id)
                            && (r.modules.contains(&id) || project.source.observed_loads)
                    })
                });
                let reason = if p == &file.path {
                    "test file"
                } else if p == "squeal.config.json" {
                    "policy file"
                } else if p.rsplit('/').next() == Some("package.json") {
                    "package manifest"
                } else if applicable.iter().any(|&i| policy.rules[i].matches(p)) {
                    "declared input"
                } else if table.find(p).is_some_and(|p| mine.contains(p)) {
                    "runner import, snapshot or unresolved candidate"
                } else if project.runner.files.contains(p)
                    || project.source.optional_files.contains(p)
                {
                    "project environment or startup module"
                } else if project.locks.contains(p) {
                    "installed dependency"
                } else if loaded {
                    "observed module load"
                } else {
                    return true;
                };
                conflicts.push((p.clone(), reason));
                false
            });
            let outside = held.as_ref().filter(|r| !r.outside.is_empty());
            let outside = outside.and_then(|r| {
                let leads = leads.get_or_init(|| listing.leads(ledger));
                leads.why(&r.outside)
            });
            let (outside, strange) = match outside {
                Some(Loaded::Behind(why)) => (Some(why), vec![]),
                Some(Loaded::Strange(files)) => (behind, files),
                None => (behind, vec![]),
            };
            let mut trees = vec![];
            let mut refused = vec![];
            let mut extra = vec![];
            let mut top = false;
            let (mut loaded, mut aliases) = (vec![], vec![]);
            for &(name, module) in globs.get(&file.project).into_iter().flatten() {
                if !mine.contains(name) {
                    continue;
                }
                let id = (file.project.clone(), module);
                if let Some(glob) = observed.globs.get_mut(&id) {
                    if expanded.insert(id) {
                        glob.expand(ledger, &mut folders)?;
                    }
                    for dir in glob.directories() {
                        extra.push(table.folder(ledger, dir)?);
                    }
                }
            }
            for &name in names.iter().filter(|&&n| table.listing(n)) {
                answered.insert(name);
            }
            if (policy.observe || project.source.observed_loads)
                && let Some(reads) = held
            {
                // Both in the order of the ids.
                let mut modules = reads.modules.iter().peekable();
                for &id in &reads.paths {
                    while modules.next_if(|&&module| module < id).is_some() {}
                    let module = modules.peek() == Some(&&id);
                    let (name, held) = table.of(ledger, id)?;
                    if !held {
                        refused.push(table.text(name).to_owned());
                    } else if runtime.is_empty() || !runtime.contains_key(table.text(name)) {
                        let linked = match leads_on {
                            true => linked.of(table, name)?,
                            false => &Input::Plain,
                        };
                        let there = match linked {
                            Input::Linked(inputs) => {
                                aliases.push(name);
                                &inputs[..]
                            }
                            _ => std::slice::from_ref(&name),
                        };
                        for &name in there {
                            if !mine.contains(name) {
                                extra.push(name);
                            }
                            if project.source.observed_loads || module {
                                loaded.push(name);
                                if stands_in {
                                    extra.extend(instead.of(ledger, listing, table, name)?);
                                }
                            }
                        }
                    }
                }
                refused.extend(reads.unnamed.iter().cloned());
                sort_utf16(&mut refused);
                let mut added = vec![];
                let expanded = reads
                    .directories
                    .expand(ledger, &mut folders, |id| added.push(id));
                // Keep additions even if expanding a later root failed: they are already named.
                if !added.is_empty() {
                    (observed.expansions.entry(reader.clone()).or_default()).extend(added);
                }
                expanded?;
                for dir in reads.directories.iter().filter(Option::is_some) {
                    extra.push(table.folder(ledger, dir)?);
                }
                top = reads.directories.has_top();
                // Only while they are on disk: neither kept nor shared, or
                // each scratch directory ever seen would re-key the test.
                trees = reads.directories.recursive().collect();
                for &dir in &trees {
                    for name in listing.reached(ledger, dir)? {
                        extra.push(table.add(&name)?);
                    }
                }
            }
            let mut led = vec![];
            if instead.linked() {
                let modules = names.iter().chain(&loaded);
                led.extend(modules.flat_map(|&m| instead.links(m)));
            }
            led.sort_unstable();
            led.dedup();
            if !led.is_empty() || observed.files.contains_key(&reader) {
                let reads = observed.files.entry(reader.clone()).or_default();
                let mut added = vec![];
                let test = file.path.as_str();
                reads.lead(ledger, table, test, &led, &mut extra, |id| added.push(id))?;
                if !added.is_empty() {
                    observed.expansions.entry(reader).or_default().extend(added);
                }
            }
            names.extend(extra.into_iter().filter(|&name| mine.insert(name)));
            // A glob, or a walk, that lists it too holds more names.
            if top && !table.find("./").is_some_and(|p| mine.contains(p)) {
                names.push(table.top()?);
            }
            let declared = applicable
                .iter()
                .flat_map(|&i| selected[i].iter().copied())
                .collect::<Vec<_>>();
            names.extend(declared.iter().filter(|&&name| mine.insert(name)));
            names.retain(|&name| !table.package(name) || listing.ignores(table.text(name)));
            let outside = outside.or_else(|| {
                let own = names.iter().map(|&name| table.text(name));
                let (who, name) = match listing.closed(ledger, own) {
                    Some(name) => ("it", name),
                    None => ("its project", project.closed.as_ref()?.as_str()),
                };
                Some(format!(
                    "{who} reads {name}, and Squeal may not open a folder on the way (permission denied)"
                ))
            });
            let refused = refused
                .into_iter()
                .map(|p| (validate(p.as_bytes()).is_ok(), p))
                .map(|(watched, p)| (p, watched))
                .collect::<Vec<_>>();
            let seen = &mut seen.get_mut(&file.project).unwrap().0;
            for name in runtime.keys() {
                share(seen, &mut project.shared, table.add(name)?);
            }
            // `inputs` finds the watched ones by their text.
            for (name, _) in refused.iter().filter(|r| r.1) {
                table.add(name)?;
            }
            for &(_, path) in &first {
                share(seen, &mut project.shared, table.of(ledger, path)?.0);
            }
            project.files.push(File {
                closure,
                paths: names,
                declared,
                loaded,
                aliases,
                walk,
                imports,
                first,
                runtime,
                conflicts,
                refused,
                partial: outside.is_some() || trees.iter().any(|&dir| !listing.whole(dir)),
                unlisted: vec![],
                outside: outside.or_else(|| policy.short(applicable)),
                strange,
                trees,
            });
        }
        table.rank();
        let mut bits = vec![];
        for file in projects.values_mut().flat_map(|p| &mut p.files) {
            table.sort(&mut file.paths, &mut bits);
        }
        Ok(Self {
            projects,
            policy,
            answered,
        })
    }
    /// Each once.
    pub fn inputs(&self, table: &Names) -> Vec<Name> {
        let mut seen = table.marks();
        let all = self.projects.values().flat_map(|p| p.inputs(table));
        all.filter(|&name| seen.insert(name)).collect()
    }
    pub fn trees(&self) -> impl Iterator<Item = Directory> {
        self.projects
            .values()
            .flat_map(|p| p.files.iter().flat_map(|f| f.trees.iter().copied()))
    }
}

fn share(seen: &mut Marks, shared: &mut Vec<Name>, name: Name) {
    if seen.insert(name) {
        shared.push(name);
    }
}

impl File<'_> {
    /// `follows`: whether the key moves with an edit of this file.
    pub fn follow(&mut self, mut follows: impl FnMut(&str) -> bool) {
        let strange = std::mem::take(&mut self.strange);
        if let Some(name) = strange.iter().find(|name| !follows(name)) {
            let why = || format!("it loads {name}, a file outside the project");
            self.outside.get_or_insert_with(why);
            self.partial = true;
        }
    }
    /// The walk, or the project, needs this input: only a run read the others.
    fn needs(&self, table: &Names, name: Name) -> bool {
        let text = table.text(name);
        self.closure.test_file.path == text
            || self.declared.contains(&name)
            || (self.closure.paths.iter()).any(|p| normal(p).is_ok_and(|p| p == text))
    }
    /// With what a run loaded as a module, as an import with a computed name.
    fn imports(&self, table: &Names, name: Name) -> bool {
        self.loaded.contains(&name) || self.needs(table, name)
    }
}

impl Project<'_> {
    /// Leave out each read in `unproved`, and each file that has the literal
    /// name of a refused one. Neither is known to stay as it is, so no result
    /// of its test counts (`File::partial`). Another unproved input is an
    /// error, for it can have come since the listing. Not one `beyond` a
    /// boundary: to list again tells no more of it, so it costs the results of
    /// its own tests, and the others keep theirs.
    pub fn withhold(
        &mut self,
        ledger: &Ledger,
        table: &Names,
        unproved: &Marks,
        beyond: &BTreeMap<Name, Boundary>,
    ) -> io::Result<()> {
        let place = |p: Name| Some((table.text(p), beyond.get(&p)?));
        // The other shared paths are graph metadata, which is in no key.
        let files = (self.runner.files.iter()).chain(&self.source.optional_files);
        let shared = files.filter_map(|p| table.find(p)).find_map(place);
        let shared = shared.map(|(text, b)| format!("its project reads {text}, a file {b}"));
        for file in &mut self.files {
            let test = file.closure.test_file.path.as_str();
            // A read that only a run made is left out below, but not an import.
            let own = file.paths.iter().copied();
            let own = own.filter(|p| beyond.contains_key(p) && file.imports(table, *p));
            let own = own.filter_map(place).next().map(|(text, b)| match text {
                _ if text == test => format!("it is a file {b}"),
                _ => format!("it imports {text}, a file {b}"),
            });
            file.outside = own.or_else(|| shared.clone()).or(file.outside.take());
            file.partial |= file.outside.is_some();
            for (name, watched) in file.refused.iter_mut().filter(|(_, watched)| *watched) {
                let id = ledger.paths().lookup(name.as_bytes());
                *watched = id.is_some_and(|id| ledger.hash(id) == Content::Absent);
                file.partial |= !*watched;
            }
            if file.paths.iter().any(|&p| unproved.contains(p)) {
                let mut paths = std::mem::take(&mut file.paths);
                // A file stays an input, held as absent. A listing has no such value.
                let stays = |p| match beyond.contains_key(&p) {
                    true => !table.listing(p) && file.imports(table, p),
                    false => file.needs(table, p),
                };
                let out = |&p: &Name| unproved.contains(p) && !stays(p);
                let listings = paths.iter().copied().filter(|&p| table.listing(p));
                let unlisted = listings.filter(out).collect();
                paths.retain(|p| !out(p));
                (file.paths, file.unlisted) = (paths, unlisted);
                file.partial = true;
            }
        }
        let unknown = |&p: &Name| unproved.contains(p) && place(p).is_none();
        match self.inputs(table).into_iter().find(unknown) {
            Some(p) => Err(invalid(format!("unproved input {}", table.text(p)))),
            None => Ok(()),
        }
    }
    /// Each once.
    pub fn inputs(&self, table: &Names) -> Vec<Name> {
        let mut seen = table.marks();
        let watched = |f: &File| {
            let refused = f.refused.iter().filter(|r| r.1);
            refused.filter_map(|r| table.find(&r.0)).collect::<Vec<_>>()
        };
        let files = self
            .files
            .iter()
            .flat_map(|f| f.paths.iter().chain(&f.aliases).copied().chain(watched(f)));
        let all = self.shared.iter().copied().chain(files);
        all.filter(|&name| seen.insert(name)).collect()
    }
}
