//! Which walks a new file can change (032-1227). Each new file ended every walk,
//! and a repository of thousands of tests was read again for it: 88 s of
//! processor time in ten edits, against 15 s in the stable version.
//!
//! The rules are those of `print.rs`, asked the other way round: that compares
//! everything that led a walk, and this asks what of it a new file is. For each
//! path that a walk names, there or not:
//! - the new file, or a folder that it stands in, has nearly its name;
//! - it is an index of a folder that the walk was in, or of the one above;
//! - a manifest in a folder above names it, or the walk came through a link.
//!
//! Whatever cannot be told ends all walks, as it always did: a setting, a
//! manifest, a link, a file that went. A project whose plugins nobody looked at
//! and a walk with a glob or with imports that are not known end too.
//!
//! **Nobody announces a file that Git ignores.** So the folders that the walks
//! name are asked themselves. A name that comes, goes or moves gives its folder
//! a new time: one `stat` for each folder, and only in one that is newer than
//! the walks are the names read. A newer one that no edit explains came
//! unannounced, and counts like the others. Of each module that a walk read, its
//! own time is asked. A folder that a walk looked into can go as well: an import
//! that failed in it fails, or does not, one level higher.
use super::aliases::Aliases;
use super::print::{
    Decided, Entry, Kind, Undecided, changed, entries, joined, last, parent, stem, there, under,
};
use super::*;
use crate::assembly::scan::{bytes_alone, incremental};
use squeal_json::Value;
use squeal_wire::runner::Change;
use std::{collections::hash_map, fs, os::unix::fs::MetadataExt};

/// So many names are looked through where nobody knows what led a walk.
const MOST: usize = 50_000;

/// Names, by the folder that they are in.
#[derive(Default)]
struct Names(HashMap<String, HashSet<String>>);

impl Names {
    fn add(&mut self, path: &str) {
        let name = last(path).to_lowercase();
        let names = self.0.entry(parent(path).to_owned()).or_default();
        names.insert(stem(&name).to_owned());
        names.insert(name);
    }
    /// The same name, whatever its ending and its case.
    fn near(&self, path: &str) -> bool {
        self.0.get(parent(path)).is_some_and(|names| {
            let name = last(path).to_lowercase();
            names.contains(stem(&name)) || names.contains(&name)
        })
    }
}

/// What a manifest says of an import.
#[derive(Default)]
struct Manifest {
    name: Option<String>,
    targets: Vec<String>,
    /// What stands before the `*` of a pattern that has several targets.
    starts: Vec<String>,
}

/// A folder as the disk has it.
#[derive(Default)]
struct Folder {
    /// It was moved here, or one above it, so all in it is new here.
    fresh: bool,
    /// Its names, if one came or went after the walks.
    names: Option<Vec<Entry>>,
    /// Those of them that came, and that no edit explains.
    new: Vec<(String, Kind)>,
}

pub(in crate::assembly) struct Came {
    root: PathBuf,
    /// When the oldest of the walks was made.
    since: i128,
    /// The paths of the edits since then: a newer time there says nothing more.
    explained: HashSet<String>,
    /// Some of the edits is a file that came after the walks.
    announced: bool,
    /// Something that can change any walk.
    all: bool,
    paths: Vec<String>,
    files: Names,
    /// Those that the new files stand in, new or not.
    folders: Names,
    /// Those with a new index.
    indexed: HashSet<String>,
    /// The folders that were looked at, and whether all in them is new.
    looked: HashMap<String, bool>,
    /// The folders that may have gone after the walks.
    lost: HashMap<String, bool>,
    /// Whether a new file changes what this folder says of an import.
    led: HashMap<String, bool>,
    manifests: HashMap<String, Arc<Manifest>>,
    /// Whether this folder finds this package as before.
    packages: HashMap<(String, String), bool>,
}

impl Came {
    /// For walks of `since`, of which these edits came later. `explained` names
    /// all edits that the disk can still show. None: they can change any walk.
    pub fn of(
        root: &Path,
        changes: &[InvalidatedPath],
        since: i128,
        explained: HashSet<String>,
    ) -> Option<Self> {
        let mut came = Self {
            root: root.into(),
            since,
            explained,
            announced: false,
            all: false,
            paths: vec![],
            files: Names::default(),
            folders: Names::default(),
            indexed: HashSet::new(),
            looked: HashMap::new(),
            lost: HashMap::new(),
            led: HashMap::new(),
            manifests: HashMap::new(),
            packages: HashMap::new(),
        };
        let mut beside = HashMap::new();
        for c in changes.iter().filter(|c| !incremental(c)) {
            let path = &*c.path;
            let is_file = || fs::symlink_metadata(root.join(path)).is_ok_and(|m| m.is_file());
            if c.kind != Change::Add || !bytes_alone(path) || !is_file() {
                return None;
            }
            // Of any name, it can be what a tsconfig extends or refers to.
            if path.ends_with(".json") {
                return None;
            }
            let dir = parent(path);
            let beside = match beside.entry(dir) {
                hash_map::Entry::Occupied(e) => e.into_mut(),
                hash_map::Entry::Vacant(e) => e.insert(entries(&root.join(dir)).ok()?),
            };
            came.announced = true;
            came.arrives(path, beside);
            came.explained.insert(path.to_owned());
        }
        (!came.all).then_some(came)
    }

    fn arrives(&mut self, path: &str, beside: &[Entry]) {
        // A walk names what a link leads to, and nothing of the link. A folder
        // of this name can have one in it.
        let (dir, mut own) = (parent(path), Names::default());
        own.add(path);
        let near = |e: &Entry| own.near(&under(dir, &e.name)) && e.name != last(path);
        self.all |= beside.iter().any(|e| e.kind != Kind::File && near(e));
        self.files.add(path);
        if stem(&last(path).to_lowercase()) == "index" {
            self.indexed.insert(dir.to_owned());
        }
        let mut dir = dir;
        while !dir.is_empty() {
            self.folders.add(dir);
            dir = parent(dir);
        }
        self.paths.push(path.to_owned());
    }

    /// The test files whose walks do not stand any more. None: all of them.
    pub fn ends<'a>(
        &mut self,
        walks: impl Iterator<Item = &'a Closure>,
        environments: &[Environment],
    ) -> Option<HashSet<TestFileRef>> {
        // Nobody knows what led some walks, but nothing led them elsewhere then.
        let quiet = !self.announced && self.nothing_came().unwrap_or(false);
        let mut projects = HashMap::new();
        for e in environments {
            let walks = e.walks.as_ref().filter(|w| quiet || !self.settings(w));
            let aliases = walks.map(|w| Aliases::of(&w.settings));
            projects.insert(e.runner.project.as_str(), aliases);
        }
        // Walks share what they name, and none goes before the end.
        let mut known = HashMap::<*const (), bool>::new();
        let mut gone = HashMap::<*const (), bool>::new();
        let mut lost = HashMap::<*const (), bool>::new();
        let mut ended = HashSet::new();
        for walk in walks {
            let project = projects.get(walk.test_file.project.as_str());
            let led = match project {
                // Something outside the worktree.
                _ if quiet => {
                    walk.own_walk && walk.globs.is_none()
                        || walk.paths.iter().any(|path| {
                            let at = Arc::as_ptr(path).cast();
                            *lost
                                .entry(at)
                                .or_insert_with(|| self.is_lost(parent(path)))
                        })
                }
                Some(Some(aliases)) => {
                    self.unknown(walk, aliases)
                        || walk.paths.iter().any(|path| {
                            let at = Arc::as_ptr(path).cast();
                            *known.entry(at).or_insert_with(|| self.leads(path))
                        })
                }
                _ => true,
            };
            let ends = led
                || walk.imports.iter().flatten().any(|i| {
                    let at = Arc::as_ptr(i).cast();
                    *gone.entry(at).or_insert_with(|| self.went(&i.path))
                });
            if self.all {
                return None;
            }
            if ends {
                ended.insert(walk.test_file.clone());
            }
        }
        Some(ended)
    }

    /// One folder, below one that is `fresh` or not.
    fn folder(&self, dir: &str, above: bool) -> Decided<Folder> {
        let at = self.root.join(dir);
        let Some(meta) = there(fs::metadata(&at))?.filter(fs::Metadata::is_dir) else {
            return Ok(Folder {
                fresh: above,
                ..Folder::default()
            });
        };
        let fresh = above || !dir.is_empty() && self.is_moved(&meta);
        if !fresh && changed(&meta) < self.since {
            return Ok(Folder::default());
        }
        let names = entries(&at)?;
        let mut new = vec![];
        for e in &names {
            let path = under(dir, &e.name);
            if self.explained.contains(&path) {
                continue;
            }
            let Some(meta) = there(fs::symlink_metadata(self.root.join(&path)))? else {
                continue;
            };
            let is_new = match e.kind {
                Kind::Folder => !self.was_there(&meta),
                _ => changed(&meta) >= self.since,
            };
            if fresh || is_new {
                new.push((path, e.kind));
            }
        }
        Ok(Folder {
            fresh,
            names: Some(names),
            new,
        })
    }

    /// A move is no change of what a folder holds, but it gives it a new time. A
    /// name that comes or goes in it gives both the same.
    fn is_moved(&self, meta: &fs::Metadata) -> bool {
        let names = i128::from(meta.mtime()) * 1_000_000_000 + i128::from(meta.mtime_nsec());
        changed(meta) >= self.since && changed(meta) > names
    }

    /// Every name that comes or goes in a folder gives that a new time, so only
    /// when it was made tells its age. Not each file system knows.
    fn was_there(&self, meta: &fs::Metadata) -> bool {
        let made = meta.created().ok();
        let made = made.and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        let made = made.map_or(changed(meta), |t| {
            i128::try_from(t.as_nanos()).unwrap_or(i128::MAX)
        });
        made < self.since && !self.is_moved(meta)
    }

    /// Before anybody asks for a name in this folder.
    fn look(&mut self, dir: &str) -> bool {
        if let Some(&fresh) = self.looked.get(dir) {
            return fresh;
        }
        let above = !dir.is_empty() && self.look(parent(dir));
        let folder = self.folder(dir, above).unwrap_or_else(|_| {
            self.all = true;
            Folder::default()
        });
        self.looked.insert(dir.to_owned(), folder.fresh);
        let Some(names) = folder.names else {
            return folder.fresh;
        };
        for (path, kind) in folder.new {
            if kind == Kind::Folder {
                self.folders.add(&path);
            } else {
                self.all |= !bytes_alone(&path);
                self.arrives(&path, &names);
            }
        }
        folder.fresh
    }

    fn look_below(&mut self, dir: &str) {
        let mut open = vec![dir.to_owned()];
        while let Some(dir) = open.pop() {
            self.look(&dir);
            let Ok(names) = entries(&self.root.join(&dir)) else {
                self.all = true;
                return;
            };
            let folders = names.iter().filter(|e| e.kind == Kind::Folder);
            let folders = folders.filter(|e| !matches!(&*e.name, "node_modules" | ".git"));
            open.extend(folders.map(|e| under(&dir, &e.name)));
        }
    }

    /// In the whole worktree.
    fn nothing_came(&self) -> Decided<bool> {
        let (mut open, mut count) = (vec![(String::new(), false)], 0);
        while let Some((dir, above)) = open.pop() {
            let folder = self.folder(&dir, above)?;
            // A package can bring others, and a tool keeps its cache there.
            if last(&dir) == "node_modules" {
                if folder.new.iter().any(|(p, _)| !last(p).starts_with('.')) {
                    return Ok(false);
                }
                continue;
            }
            let names = match folder.names {
                Some(names) => names,
                None => entries(&self.root.join(&dir))?,
            };
            count += names.len();
            if count > MOST {
                return Err(Undecided);
            }
            // Another checkout.
            if !dir.is_empty() && names.iter().any(|e| e.name == ".git") {
                continue;
            }
            if folder.new.iter().any(|(_, kind)| *kind != Kind::Folder) {
                return Ok(false);
            }
            let folders = names.iter().filter(|e| e.kind == Kind::Folder);
            let folders = folders.filter(|e| e.name != ".git");
            open.extend(folders.map(|e| (under(&dir, &e.name), folder.fresh)));
        }
        Ok(true)
    }

    /// This folder is not there, and the one that it would be in had a name come
    /// or go since the walks. Nothing tells which.
    fn is_lost(&mut self, dir: &str) -> bool {
        if let Some(&known) = self.lost.get(dir) {
            return known;
        }
        let meta = |dir: &str| {
            let meta = fs::metadata(self.root.join(dir)).ok();
            meta.filter(fs::Metadata::is_dir)
        };
        let lost = !dir.is_empty() && meta(dir).is_none() && {
            let above = meta(parent(dir)).map(|m| changed(&m) >= self.since);
            above.unwrap_or_else(|| self.is_lost(parent(dir)))
        };
        self.lost.insert(dir.to_owned(), lost);
        lost
    }

    /// A module that the walk read is no more, or it is another one, and no edit
    /// said so.
    fn went(&self, path: &str) -> bool {
        let meta = fs::symlink_metadata(self.root.join(path));
        meta.map_or(true, |m| {
            changed(&m) >= self.since && !self.explained.contains(path)
        })
    }

    fn settings(&mut self, walks: &WalkSettings) -> bool {
        for folder in &walks.folders {
            self.look_below(folder);
        }
        let inside = |folder: &String| {
            let folder = format!("{folder}/");
            self.paths.iter().any(|p| p.starts_with(&folder))
        };
        walks.folders.iter().any(inside) || walks.targets.iter().any(|t| self.names(t))
    }

    /// Whether what an alias stands for is another one now. The usual one is a
    /// folder, `@` for `src`: a walk names what it found below that by itself.
    fn names(&mut self, target: &str) -> bool {
        let fresh = self.look(target);
        let meta = fs::symlink_metadata(self.root.join(target));
        let was_folder = meta.is_ok_and(|m| m.is_dir() && self.was_there(&m));
        if fresh || !was_folder {
            return self.leads(target);
        }
        self.files.near(target) || self.indexed.contains(target) || self.is_led(target)
    }

    /// Its lists do not say all that it was made from.
    fn unknown(&mut self, walk: &Closure, aliases: &Aliases) -> bool {
        let Some(packages) = walk.packages.as_ref().filter(|_| walk.imports.is_some()) else {
            return true;
        };
        walk.own_walk
            || walk.globs.is_some()
            || packages.imports.iter().any(|p| match p.name.as_str() {
                Some(name) => aliases.take(name) || !self.package(&p.from, name),
                None => true,
            })
    }

    /// A package is installed, or there is none of this name (`Aliases` for what
    /// an alias takes). A link to a folder of the project, or the importer's own
    /// name, can lead to a new file.
    fn package(&mut self, from: &str, name: &str) -> bool {
        let key = (from.to_owned(), name.to_owned());
        if let Some(&known) = self.packages.get(&key) {
            return known;
        }
        let holds = self.finds(from, name).unwrap_or(false);
        self.packages.insert(key, holds);
        holds
    }

    fn finds(&mut self, from: &str, name: &str) -> Decided<bool> {
        let mut dir = from;
        loop {
            let at = self.root.join(under(&under(dir, "node_modules"), name));
            if let Some(meta) = there(fs::symlink_metadata(&at))? {
                if !self.was_there(&meta) {
                    return Ok(false);
                }
                let real = there(fs::canonicalize(&at))?;
                return Ok(real.is_some_and(|p| p.iter().any(|part| part == "node_modules")));
            }
            if self.manifest(dir)?.name.as_deref() == Some(name) {
                return Ok(false);
            }
            if dir.is_empty() {
                return Ok(true);
            }
            dir = parent(dir);
        }
    }

    /// Whether a new file can take over what this path stands for.
    fn leads(&mut self, path: &str) -> bool {
        // The runner does not tell of a `.` or `..` that led nowhere.
        let dir = parent(path);
        self.stands_for(path)
            || self.indexed.contains(dir)
            || self.indexed.contains(parent(dir))
            || self.is_lost(dir)
            || self.is_led(dir)
            || self.is_no_file(path) && self.is_led(path)
    }

    fn stands_for(&mut self, path: &str) -> bool {
        self.look(parent(path));
        // A resolver takes a file before a folder of its name.
        let is_no_file = self.is_no_file(path);
        if is_no_file {
            self.look(path);
        }
        self.files.near(path) || is_no_file && self.folders.near(path)
    }

    fn is_no_file(&self, path: &str) -> bool {
        !fs::symlink_metadata(self.root.join(path)).is_ok_and(|m| m.is_file())
    }

    /// The same for all that a folder and those above it lead.
    fn is_led(&mut self, dir: &str) -> bool {
        if let Some(&known) = self.led.get(dir) {
            return known;
        }
        let above = !dir.is_empty() && self.is_led(parent(dir));
        let led = above || self.leads_here(dir).unwrap_or(true);
        self.led.insert(dir.to_owned(), led);
        led
    }

    fn leads_here(&mut self, dir: &str) -> Decided<bool> {
        if !dir.is_empty() {
            self.look(parent(dir));
            let meta = there(fs::symlink_metadata(self.root.join(dir)))?;
            if self.files.near(dir) || meta.is_some_and(|m| m.is_symlink()) {
                return Ok(true);
            }
        }
        let manifest = self.manifest(dir)?;
        for start in &manifest.starts {
            let is_folder = fs::metadata(self.root.join(start)).is_ok_and(|m| m.is_dir());
            self.look_below(if is_folder { start } else { parent(start) });
        }
        let begins = |start: &String| self.paths.iter().any(|p| p.starts_with(&**start));
        Ok(manifest.starts.iter().any(begins)
            || manifest.targets.iter().any(|to| self.stands_for(to)))
    }

    fn manifest(&mut self, dir: &str) -> Decided<Arc<Manifest>> {
        if let Some(known) = self.manifests.get(dir) {
            return Ok(known.clone());
        }
        let bytes = there(fs::read(self.root.join(under(dir, "package.json"))))?;
        let text = String::from_utf8_lossy(bytes.as_deref().unwrap_or_default());
        // Vite cannot read a module below a manifest with a fault.
        let json = squeal_json::parse(&text).unwrap_or(Value::Null);
        let mut manifest = Manifest {
            name: json["name"].as_str().map(str::to_owned),
            ..Manifest::default()
        };
        for field in ["main", "module", "exports", "imports", "browser", "source"] {
            let any = matches!(field, "main" | "module");
            manifest.read(&json[field], (dir, any), None);
        }
        let manifest = Arc::new(manifest);
        self.manifests.insert(dir.to_owned(), manifest.clone());
        Ok(manifest)
    }
}

impl Manifest {
    /// `star`: for a pattern, whether it has several targets.
    fn read(&mut self, value: &Value, at: (&str, bool), star: Option<bool>) {
        match value {
            Value::String(text) => {
                let text = text.to_string_lossy();
                if !(at.1 || text.starts_with('.')) {
                    return;
                }
                match star {
                    None => self.targets.extend(joined(at.0, &text)),
                    // It led to a file that the walk names, or it led nowhere.
                    Some(false) => {}
                    Some(true) => {
                        let start = text.split('*').next().unwrap_or_default();
                        let start = joined(at.0, start);
                        self.starts.push(start.unwrap_or_else(|| at.0.to_owned()));
                    }
                }
            }
            Value::Array(list) => {
                let star = star.map(|_| true);
                list.iter().for_each(|v| self.read(v, at, star));
            }
            Value::Object(fields) => {
                for (key, v) in fields.iter() {
                    let star = match star {
                        Some(_) => Some(true),
                        None => key.to_string_lossy().contains('*').then_some(false),
                    };
                    self.read(v, at, star);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
