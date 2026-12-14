//! JS/TS static import graph via `oxc_parser` and `oxc_resolver` (row 032-281).
mod closures;
mod glob;
mod loader;
mod modules;
mod packages;
mod parse;
mod paths;
mod preloads;
mod queries;
mod resolver;
mod tsconfig;

use closures::ClosureIndex;
pub use loader::{GraphOptions, LoaderChain, Preload, read_loader_chain};
use modules::ModuleTable;
pub use parse::{ParsedModule, ParsedSpecifier, SpecifierKind, parse_module};
use paths::Id;
pub use preloads::INPUTS_HINT;
use preloads::Preloads;
use resolver::Batch;
pub use squeal_keys::packages::{PackageImport, RunnerPackages};
use std::{
    io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

#[derive(Debug, PartialEq, Eq)]
pub struct StaticClosure<T = ()> {
    pub test_file: T,
    pub paths: Vec<String>,
    pub complete: bool,
    pub incomplete: Vec<String>,
}
pub type TestFileClosure = StaticClosure<String>;

#[derive(Debug, PartialEq, Eq)]
pub struct AffectedPaths {
    pub direct: Vec<String>,
    pub transitive: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FileImports {
    pub path: String,
    pub sha1: String,
    pub static_paths: Vec<String>,
    pub dynamic: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Add,
    Change,
    Delete,
}

#[derive(Debug)]
pub struct InvalidatedPath {
    pub path: String,
    pub kind: Change,
}

/// One project's static graph. All test files and changed paths are POSIX
/// paths relative to `root`, not to the loader's `cwd`.
pub struct Graph {
    root: PathBuf,
    cwd: PathBuf,
    chain: LoaderChain,
    options: GraphOptions,
    table: ModuleTable,
    tests: Vec<Id>,
    preloads: Preloads,
    index: OnceLock<ClosureIndex>,
}

impl Graph {
    pub fn new(
        root: impl AsRef<Path>,
        cwd: impl AsRef<Path>,
        argv: &[&str],
        tests: &[&str],
    ) -> io::Result<Self> {
        Self::with_options(
            root,
            cwd,
            read_loader_chain(argv),
            GraphOptions::default(),
            tests,
        )
    }

    pub fn with_options(
        root: impl AsRef<Path>,
        cwd: impl AsRef<Path>,
        chain: LoaderChain,
        options: GraphOptions,
        tests: &[&str],
    ) -> io::Result<Self> {
        let root = root.as_ref().canonicalize()?;
        let cwd = root.join(cwd).canonicalize()?;
        let table = ModuleTable::new(root.clone(), chain.tsx);
        let mut graph = Self {
            root,
            cwd,
            chain,
            options,
            table,
            tests: vec![],
            preloads: Preloads::default(),
            index: OnceLock::new(),
        };
        graph.tests = tests
            .iter()
            .map(|name| graph.table.paths.intern(name))
            .collect();
        graph.build();
        Ok(graph)
    }

    fn build(&mut self) {
        let mut batch = Batch::new(&self.root, &self.cwd, &self.chain, &self.options);
        self.preloads = Preloads::resolve(&mut self.table, &self.cwd, &self.chain, &mut batch);
        let mut roots = self.preloads.roots.clone();
        roots.extend(&self.tests);
        self.table.reach(&mut batch, roots);
        self.index.take();
    }

    fn current(&self) -> &ClosureIndex {
        self.index
            .get_or_init(|| ClosureIndex::new(&self.table, &self.tests, &self.preloads))
    }

    pub fn set_test_files(&mut self, tests: &[&str]) {
        self.tests = tests
            .iter()
            .map(|name| self.table.paths.intern(name))
            .collect();
        let mut batch = Batch::new(&self.root, &self.cwd, &self.chain, &self.options);
        self.table.reach(&mut batch, self.tests.clone());
        self.index.take();
    }

    /// Add/delete and resolution reads can change any edge. Re-resolve the
    /// graph from cached parses; otherwise reparse only the changed modules.
    pub fn invalidate(&mut self, changed: &[InvalidatedPath]) {
        let structural = changed.iter().any(|change| {
            let name = change.path.rsplit('/').next().unwrap();
            change.kind != Change::Change
                || name == "package.json"
                || (name.starts_with("tsconfig") && name.ends_with(".json"))
                || self.table.paths.get(&change.path).is_some_and(|id| {
                    self.table.reads.contains(&id) || self.preloads.extra.contains(&id)
                })
        });
        let ids: Vec<_> = changed
            .iter()
            .filter_map(|c| self.table.paths.get(&c.path))
            .collect();
        if structural {
            for id in ids {
                self.table.forget(id);
            }
            self.table.nodes.clear();
            self.table.reads.clear();
            self.build();
        } else if !ids.is_empty() {
            let mut batch = Batch::new(&self.root, &self.cwd, &self.chain, &self.options);
            for id in ids {
                if self.table.reparse(&mut batch, id) {
                    self.index.take();
                }
            }
        }
    }
}
