//! Which walks a new file can change (032-1227). Each new file ended every walk,
//! and a repository of thousands of tests was read again for it: 88 s of
//! processor time in ten edits, against 15 s in the stable version.
//!
//! The rules are those of `print.rs`, asked the other way round: that compares
//! everything that led a walk, and this asks what of it a new file is. For each
//! path that a walk names, there or not:
//! - the new file, or a folder that it stands in, has nearly its name;
//! - it is an index of the folder whose manifest the walk looked for;
//! - a manifest in a folder above names it, or the walk came through a link.
//!
//! Whatever cannot be told ends all walks, as it always did: a project whose
//! plugins nobody looked at, a walk with a glob or a module without imports
//! that are known, a setting, a manifest, a link, a file that went.
use super::aliases::Aliases;
use super::print::{Decided, Kind, entries, joined, last, parent, stem, there, under};
use super::*;
use crate::assembly::scan::{bytes_alone, incremental};
use squeal_json::Value;
use squeal_wire::runner::Change;
use std::{collections::hash_map::Entry, fs};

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

pub(in crate::assembly) struct Came {
    root: PathBuf,
    paths: Vec<String>,
    files: Names,
    /// Those that the new files stand in, new or not.
    folders: Names,
    /// Those with a new index.
    indexed: HashSet<String>,
    /// Whether a new file changes what this folder says of an import.
    led: HashMap<String, bool>,
    manifests: HashMap<String, Arc<Manifest>>,
    /// Whether this folder finds this package as before.
    packages: HashMap<(String, String), bool>,
}

impl Came {
    /// None: these edits can change any walk.
    pub fn of(root: &Path, changes: &[InvalidatedPath]) -> Option<Self> {
        let mut came = Self {
            root: root.into(),
            paths: vec![],
            files: Names::default(),
            folders: Names::default(),
            indexed: HashSet::new(),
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
            // A walk names what a link leads to, and nothing of the link. A
            // folder of this name can have one in it.
            let dir = parent(path);
            let beside = match beside.entry(dir) {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => e.insert(entries(&root.join(dir)).ok()?),
            };
            let mut own = Names::default();
            own.add(path);
            let near = |name: &str| own.near(&under(dir, name));
            if beside.iter().any(|e| e.kind != Kind::File && near(&e.name)) {
                return None;
            }
            came.files.add(path);
            if stem(&last(path).to_lowercase()) == "index" {
                came.indexed.insert(dir.to_owned());
            }
            let mut dir = dir;
            while !dir.is_empty() {
                came.folders.add(dir);
                dir = parent(dir);
            }
            came.paths.push(path.to_owned());
        }
        Some(came)
    }

    /// The test files whose walks these files can change.
    pub fn ends<'a>(
        &mut self,
        walks: impl Iterator<Item = &'a Closure>,
        environments: &[Environment],
    ) -> HashSet<TestFileRef> {
        let mut projects = HashMap::new();
        for e in environments {
            let walks = e.walks.as_ref().filter(|w| !self.settings(w));
            let aliases = walks.map(|w| Aliases::of(&w.settings));
            projects.insert(e.runner.project.as_str(), aliases);
        }
        // Walks share the paths that they name, and none goes before the end.
        let mut known = HashMap::<*const (), bool>::new();
        let ended = walks.filter(|walk| {
            let project = projects.get(walk.test_file.project.as_str());
            let Some(Some(aliases)) = project else {
                return true;
            };
            self.unknown(walk, aliases)
                || walk.paths.iter().any(|path| {
                    let at = Arc::as_ptr(path).cast();
                    *known.entry(at).or_insert_with(|| self.leads(path))
                })
        });
        ended.map(|walk| walk.test_file.clone()).collect()
    }

    fn settings(&mut self, walks: &WalkSettings) -> bool {
        let inside = |folder: &String| {
            let folder = format!("{folder}/");
            self.paths.iter().any(|p| p.starts_with(&folder))
        };
        walks.folders.iter().any(inside) || walks.targets.iter().any(|t| self.names(t))
    }

    /// Whether what an alias stands for is another one now. The usual one is a
    /// folder, `@` for `src`: a walk names what it found below that by itself.
    fn names(&mut self, target: &str) -> bool {
        if !self.was_folder(target) {
            return self.leads(target);
        }
        self.files.near(target) || self.indexed.contains(target) || self.is_led(target)
    }

    /// It is a folder, and holds more than what came.
    fn was_folder(&self, path: &str) -> bool {
        let at = self.root.join(path);
        let came = |name: &str| {
            let path = under(path, name);
            self.files.near(&path) || self.folders.near(&path)
        };
        fs::symlink_metadata(&at).is_ok_and(|m| m.is_dir())
            && entries(&at).is_ok_and(|all| all.iter().any(|e| !came(&e.name)))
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
    /// an alias takes). A link to a folder
    /// of the project, or the importer's own name, can lead to a new file.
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
            if there(fs::symlink_metadata(&at))?.is_some() {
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
        self.stands_for(path) || {
            let (name, dir) = (last(path), parent(path));
            name == "package.json" && self.indexed.contains(dir)
                || self.is_led(dir)
                || self.is_no_file(path) && self.is_led(path)
        }
    }

    fn stands_for(&self, path: &str) -> bool {
        // A resolver takes a file before a folder of its name.
        self.files.near(path) || self.folders.near(path) && self.is_no_file(path)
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
            let meta = there(fs::symlink_metadata(self.root.join(dir)))?;
            if self.files.near(dir) || meta.is_some_and(|m| m.is_symlink()) {
                return Ok(true);
            }
        }
        let manifest = self.manifest(dir)?;
        let begins = |start: &String| self.paths.iter().any(|p| p.starts_with(&**start));
        Ok(manifest.targets.iter().any(|to| self.stands_for(to))
            || manifest.starts.iter().any(begins))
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
