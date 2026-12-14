//! Parses survive structural changes. Resolution is scoped to one search path
//! generation. Ordinary edits only evict a single parse and its outgoing edges.
use super::{
    ParsedPython, SearchPath, parse,
    paths::{Id, Paths},
    resolver::Resolver,
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

#[derive(Default, PartialEq, Eq)]
pub(super) struct Module {
    pub deps: HashSet<Id>,
    pub plugins: HashSet<Id>,
    pub candidates: HashSet<Id>,
    pub incomplete: Vec<String>,
}
impl Module {
    pub fn one_hop(&self, id: Id) -> bool {
        self.deps.contains(&id) || self.plugins.contains(&id) || self.candidates.contains(&id)
    }
}

pub(super) struct Modules {
    parser: tree_sitter::Parser,
    parses: HashMap<Id, Result<ParsedPython, String>>,
    pub nodes: HashMap<Id, Module>,
    pub resolver: Resolver,
}
impl Modules {
    pub fn new() -> Self {
        Self {
            parser: parse::parser(),
            parses: HashMap::new(),
            nodes: HashMap::new(),
            resolver: Resolver::default(),
        }
    }
    pub fn reset(&mut self) {
        self.nodes.clear();
        self.resolver = Resolver::default();
    }
    pub fn drop_parse(&mut self, id: Id) {
        self.parses.remove(&id);
    }
    pub fn reparse(&mut self, paths: &mut Paths, search: &SearchPath, id: Id) -> bool {
        self.drop_parse(id);
        let Some(old) = self.nodes.remove(&id) else {
            return false;
        };
        self.reach(paths, search, vec![id]);
        old != self.nodes[&id]
    }
    pub fn reach(&mut self, paths: &mut Paths, search: &SearchPath, mut todo: Vec<Id>) {
        while let Some(id) = todo.pop() {
            if self.nodes.contains_key(&id) {
                continue;
            }
            let parsed = self.parses.entry(id).or_insert_with(|| {
                fs::read(paths.abs(id))
                    .map(|bytes| parse::parse(&mut self.parser, &String::from_utf8_lossy(&bytes)))
                    .map_err(|e| format!("{}: cannot read: {e}", paths.rel(id)))
            });
            let node = match parsed {
                Ok(parsed) => resolve(&mut self.resolver, paths, search, id, parsed),
                Err(reason) => Module {
                    incomplete: vec![reason.clone()],
                    ..Default::default()
                },
            };
            todo.extend(
                node.deps
                    .iter()
                    .chain(&node.plugins)
                    .filter(|p| !self.nodes.contains_key(p)),
            );
            self.nodes.insert(id, node);
        }
    }
}

/// The contiguous package ancestry, not every directory below a sys.path root.
fn parents(
    resolver: &mut Resolver,
    paths: &mut Paths,
    path: &Path,
    deps: &mut HashSet<Id>,
) -> Vec<String> {
    let mut pkg = vec![];
    for dir in path.ancestors().skip(1) {
        let init = dir.join("__init__.py");
        if !resolver.is_file(&init) {
            break;
        }
        let Some(id) = paths.intern(&init) else {
            break;
        };
        deps.insert(id);
        if let Some(name) = dir.file_name() {
            pkg.push(name.to_string_lossy().into_owned());
        }
    }
    pkg.reverse();
    pkg
}

fn resolve(
    resolver: &mut Resolver,
    paths: &mut Paths,
    search: &SearchPath,
    id: Id,
    parsed: &ParsedPython,
) -> Module {
    let mut node = Module::default();
    let path = paths.abs(id);
    let pkg = parents(resolver, paths, &path, &mut node.deps);
    for import in &parsed.imports {
        let mut target = import.module.clone();
        if import.level > 0 {
            if import.level > pkg.len() {
                continue;
            }
            let base = pkg[..pkg.len() + 1 - import.level].join(".");
            target = if target.is_empty() {
                base
            } else {
                format!("{base}.{target}")
            };
        }
        if resolver.resolve(paths, search, &target, &mut node.deps, &mut node.candidates) {
            for name in &import.names {
                resolver.resolve(
                    paths,
                    search,
                    &format!("{target}.{name}"),
                    &mut node.deps,
                    &mut node.candidates,
                );
            }
        }
    }
    for name in &parsed.pytest_plugins {
        resolver.resolve(paths, search, name, &mut node.plugins, &mut node.candidates);
    }
    node.deps.remove(&id);
    node.plugins.remove(&id);
    let mut reason = |line: usize, why: &str| {
        node.incomplete
            .push(format!("{}:{line}: {why}", paths.rel(id)))
    };
    for &line in &parsed.computed {
        reason(line, "computed import");
    }
    if let Some(line) = parsed.error_line {
        reason(line, "does not parse");
    }
    if let Some(line) = parsed.pytest_plugins_computed {
        reason(line, "computed pytest_plugins");
    }
    node
}
