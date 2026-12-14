use super::{
    PackageImport, ParsedModule, SpecifierKind, glob,
    packages::{installed_package, package},
    parse_module,
    paths::{Id, Paths, relative},
    resolver::{Batch, installed},
};
use squeal_keys::digest::sha1_hex;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(super) struct Node {
    pub deps: Vec<Id>,
    pub statics: HashSet<Id>,
    pub reads: HashSet<Id>,
    pub candidates: HashSet<Id>,
    pub incomplete: Vec<String>,
    pub pairs: Vec<(Id, Id)>,
    pub packages: Vec<PackageImport>,
    pub builtins: Vec<String>,
}

impl Node {
    pub fn one_hop(&self, id: Id) -> bool {
        self.deps.contains(&id) || self.reads.contains(&id) || self.candidates.contains(&id)
    }
    pub fn paths(&self) -> impl Iterator<Item = Id> + '_ {
        self.deps
            .iter()
            .chain(&self.reads)
            .chain(&self.candidates)
            .copied()
    }
    fn add(&mut self, paths: &mut Paths, root: &Path, target: &Path, dynamic: bool) -> bool {
        let Ok(rel) = target.strip_prefix(root) else {
            return false;
        };
        if installed(rel) {
            if let Some(entry) = installed_package(&rel.to_string_lossy()) {
                self.packages.push(entry);
            } else {
                self.builtins.push("module".into());
            }
        } else {
            let id = paths.at(root, target);
            self.deps.push(id);
            if !dynamic {
                self.statics.insert(id);
            }
        }
        true
    }
}

#[derive(Default)]
struct Parse {
    module: ParsedModule,
    sha1: Option<String>,
}

fn read(file: &Path, name: &str) -> Parse {
    if matches!(
        file.extension().and_then(|e| e.to_str()),
        Some("js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" | "mts" | "cts")
    ) && let Ok(bytes) = fs::read(file)
    {
        return Parse {
            module: parse_module(&String::from_utf8_lossy(&bytes), name),
            sha1: Some(sha1_hex(&[&bytes])),
        };
    }
    // Non-code leaves and files that vanished between listing and reading.
    Parse::default()
}

#[derive(Default)]
pub(super) struct ModuleTable {
    pub paths: Paths,
    pub reads: HashSet<Id>,
    pub nodes: HashMap<Id, Node>,
    parses: HashMap<Id, Parse>,
    pub root: PathBuf,
    pub tsx: bool,
}

impl ModuleTable {
    pub fn new(root: PathBuf, tsx: bool) -> Self {
        Self {
            root,
            tsx,
            ..Default::default()
        }
    }
    pub fn sha1(&self, id: Id) -> Option<&str> {
        self.parses.get(&id)?.sha1.as_deref()
    }
    pub fn imports_module(&self, id: Id) -> bool {
        self.parses[&id]
            .module
            .specifiers
            .iter()
            .any(|s| matches!(s.specifier.as_str(), "module" | "node:module"))
    }
    pub fn forget(&mut self, id: Id) {
        self.parses.remove(&id);
    }
    pub fn reach(&mut self, resolver: &mut Batch, mut pending: Vec<Id>) {
        while let Some(id) = pending.pop() {
            if self.nodes.contains_key(&id) {
                continue;
            }
            let node = self.resolve(resolver, id);
            pending.extend(&node.deps);
            self.nodes.insert(id, node);
        }
    }
    pub fn reparse(&mut self, resolver: &mut Batch, id: Id) -> bool {
        self.forget(id);
        if !self.nodes.contains_key(&id) {
            return false;
        }
        let node = self.resolve(resolver, id);
        let before = self.nodes.insert(id, node).unwrap();
        let after = &self.nodes[&id];
        // Package-only, static/dynamic and hash changes are read directly
        // from the table. They don't change membership of any closure.
        if before.deps == after.deps
            && before.reads == after.reads
            && before.candidates == after.candidates
        {
            return false;
        }
        self.reach(resolver, after.deps.clone());
        true
    }
    fn resolve(&mut self, resolver: &mut Batch, id: Id) -> Node {
        let root = &self.root;
        let file = root.join(self.paths.name(id));
        let dir = file.parent().unwrap();
        let parsed = &self
            .parses
            .entry(id)
            .or_insert_with(|| read(&file, self.paths.name(id)))
            .module;
        let mut node = Node {
            incomplete: parsed.incomplete.clone(),
            ..Default::default()
        };
        if parsed.unnamed {
            node.builtins.push("module".into());
        }
        if parsed.specifiers.is_empty() {
            return node;
        }
        let (commonjs, manifest) = resolver.format(&file);
        if let Some(path) = manifest {
            node.reads.insert(self.paths.at(root, &path));
        }
        for spec in &parsed.specifiers {
            let name = &spec.specifier;
            if spec.kind == SpecifierKind::Glob {
                if let Some(matches) = glob::expand(dir, name, self.tsx) {
                    for target in matches {
                        node.add(&mut self.paths, root, &target, true);
                    }
                } else {
                    node.incomplete.push(format!(
                        "import(`{name}`) in {} has no static glob",
                        self.paths.name(id)
                    ));
                    node.builtins.push("module".into());
                }
                continue;
            }
            let require = spec.kind == SpecifierKind::Require
                || commonjs && spec.kind == SpecifierKind::Import;
            let resolved = resolver.resolve(dir, name, require);
            if resolved.builtin {
                let builtin = name
                    .strip_prefix("node:")
                    .unwrap_or(name)
                    .split('/')
                    .next()
                    .unwrap();
                node.builtins.push(builtin.into());
                continue;
            }
            let dynamic = spec.kind == SpecifierKind::Dynamic;
            if !resolved
                .target
                .is_some_and(|target| node.add(&mut self.paths, root, &target, dynamic))
                && dir.starts_with(root)
                && let Some(entry) = package(&relative(root, dir), name)
            {
                node.packages.push(entry);
            }
            node.reads
                .extend(resolved.reads.iter().map(|p| self.paths.at(root, p)));
            node.candidates
                .extend(resolved.candidates.iter().map(|p| self.paths.at(root, p)));
            if let Some((js, ts)) = resolved.pair {
                node.pairs
                    .push((self.paths.at(root, &js), self.paths.at(root, &ts)));
            }
        }
        let mut seen = HashSet::new();
        node.deps.retain(|id| seen.insert(*id));
        self.reads.extend(&node.reads);
        node
    }
}
