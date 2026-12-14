use super::{
    AffectedPaths, PytestGraphOptions, SearchPath, StaticClosure, TestFileClosure,
    closures::{ClosureIndex, walk},
    derive::clean,
    modules::Modules,
    paths::{Id, Paths},
    search_path,
};
use squeal_keys::js::sort_utf16;
use std::{
    collections::HashSet,
    io,
    path::{Component, Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Add,
    Delete,
    Change,
}
#[derive(Debug, Clone, Copy)]
pub struct InvalidatedPath<'a> {
    pub path: &'a str,
    pub kind: ChangeKind,
}

/// One pytest project. Test roots and all closure/reverse edges are path ids.
pub struct PytestGraph {
    opts: PytestGraphOptions,
    paths: Paths,
    chains: Vec<(Id, Vec<Id>)>,
    table: Modules,
    search: SearchPath,
    index: Option<ClosureIndex>,
}

impl PytestGraph {
    pub fn new(mut opts: PytestGraphOptions) -> io::Result<Self> {
        opts.root = opts.root.canonicalize()?;
        opts.cwd = opts.cwd.canonicalize()?;
        let real = |p: PathBuf| {
            let full = clean(&opts.cwd.join(p));
            full.canonicalize().unwrap_or(full)
        };
        opts.rootdir = opts.rootdir.map(real);
        opts.config_file = opts.config_file.map(real);
        opts.env = opts.env.map(real);
        opts.pythonpath = opts.pythonpath.into_iter().map(real).collect();
        let mut paths = Paths::new(&opts);
        let files = std::mem::take(&mut opts.test_files);
        let tests = listing(&mut paths, files.iter().map(String::as_str))?;
        let mut table = Modules::new();
        let (chains, search) = build(&opts, &mut paths, &mut table, tests);
        Ok(Self {
            opts,
            paths,
            chains,
            table,
            search,
            index: None,
        })
    }
    fn current(&mut self) -> &ClosureIndex {
        self.index
            .get_or_insert_with(|| ClosureIndex::build(&self.table, &self.chains))
    }
    pub fn search_path(&self) -> &SearchPath {
        &self.search
    }
    pub fn notes(&self) -> Vec<String> {
        self.search
            .notes
            .iter()
            .map(|s| format!("pytest: {s}"))
            .collect()
    }
    pub fn closure(&mut self, test_file: &str) -> Result<TestFileClosure, String> {
        let id = self.paths.find(test_file);
        self.current();
        let raw = id
            .and_then(|id| self.index.as_ref()?.closures.get(&id))
            .ok_or_else(|| {
                format!("pytest graph: {test_file} is not a test file of this project")
            })?;
        let StaticClosure {
            paths,
            complete,
            incomplete,
        } = raw.present(&self.paths);
        Ok(TestFileClosure {
            test_file: test_file.into(),
            paths,
            complete,
            incomplete,
        })
    }
    /// Pytest entry points and -p plugins do not load a test's conftest chain.
    pub fn plugin_closure(&mut self, modules: &[&str]) -> StaticClosure {
        let mut roots = HashSet::new();
        let mut candidates = HashSet::new();
        for module in modules {
            self.table.resolver.resolve(
                &mut self.paths,
                &self.search,
                module,
                &mut roots,
                &mut candidates,
            );
        }
        self.table.reach(
            &mut self.paths,
            &self.search,
            roots.iter().copied().collect(),
        );
        let mut closure = walk(&self.table, roots);
        closure.members.extend(candidates);
        closure.present(&self.paths)
    }
    pub fn incomplete_closures(&mut self) -> Vec<(String, Vec<String>)> {
        self.current();
        self.chains
            .iter()
            .filter_map(|(id, _)| {
                let raw = self.index.as_ref()?.closures.get(id)?;
                (!raw.incomplete.is_empty())
                    .then(|| (self.paths.rel(*id).into(), raw.incomplete.clone()))
            })
            .collect()
    }
    /// Direct wins over transitive even across different changes in a batch.
    pub fn affected(&mut self, changed: &[&str]) -> AffectedPaths {
        self.current();
        let index = self.index.as_ref().unwrap();
        let mut direct = HashSet::new();
        let mut transitive = HashSet::new();
        for &path in changed {
            if let Some(dir) = Path::new(path)
                .parent()
                .filter(|_| Path::new(path).ends_with("conftest.py"))
            {
                for &(file, _) in &self.chains {
                    if Path::new(self.paths.rel(file)).starts_with(dir) {
                        direct.insert(file);
                    }
                }
            }
            let Some(id) = self.paths.find(path) else {
                continue;
            };
            if index.closures.contains_key(&id) {
                direct.insert(id);
            }
            for &file in index.holders.get(&id).into_iter().flatten() {
                if self.table.nodes[&file].one_hop(id) {
                    direct.insert(file);
                } else {
                    transitive.insert(file);
                }
            }
        }
        transitive.retain(|id| !direct.contains(id));
        AffectedPaths {
            direct: self.paths.sorted(direct),
            transitive: self.paths.sorted(transitive),
        }
    }
    pub fn set_test_files(&mut self, files: &[&str]) -> io::Result<()> {
        let tests = listing(&mut self.paths, files.iter().copied())?;
        self.rebuild(tests);
        Ok(())
    }
    fn rebuild(&mut self, tests: Vec<Id>) {
        (self.chains, self.search) = build(&self.opts, &mut self.paths, &mut self.table, tests);
        self.index = None;
    }
    pub fn invalidate(&mut self, changes: &[InvalidatedPath<'_>]) {
        let structural = changes.iter().any(|change| {
            let path = change.path;
            let base = path.rsplit('/').next().unwrap_or_default();
            (change.kind != ChangeKind::Change && path.ends_with(".py"))
                || base.ends_with(".pth")
                || matches!(
                    base,
                    "pyvenv.cfg"
                        | "pyproject.toml"
                        | "setup.cfg"
                        | ".python-version"
                        | "pytest.ini"
                        | ".pytest.ini"
                        | "pytest.toml"
                        | ".pytest.toml"
                        | "tox.ini"
                )
                || self
                    .opts
                    .config_file
                    .as_ref()
                    .is_some_and(|cfg| self.opts.root.join(path) == *cfg)
        });
        for change in changes {
            let Some(id) = self.paths.find(change.path) else {
                continue;
            };
            if structural {
                self.table.drop_parse(id);
            } else if self.table.reparse(&mut self.paths, &self.search, id) {
                self.index = None;
            }
        }
        if structural {
            self.rebuild(self.chains.iter().map(|(id, _)| *id).collect());
        }
    }
}

fn listing<'a>(paths: &mut Paths, files: impl Iterator<Item = &'a str>) -> io::Result<Vec<Id>> {
    files
        .map(|file| {
            if Path::new(file)
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
                && let Some(id) = paths.intern(&paths.root().join(file))
            {
                return Ok(id);
            }
            Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("pytest graph: invalid worktree test path {file}"),
            ))
        })
        .collect()
}

type Chains = Vec<(Id, Vec<Id>)>;
fn build(
    opts: &PytestGraphOptions,
    paths: &mut Paths,
    table: &mut Modules,
    tests: Vec<Id>,
) -> (Chains, SearchPath) {
    let top = opts.rootdir.as_ref().unwrap_or(&opts.cwd);
    let mut modules = HashSet::new();
    let mut chains = vec![];
    for test in tests {
        let mut chain = vec![];
        modules.insert(test);
        for dir in paths.abs(test).ancestors().skip(1) {
            let file = dir.join("conftest.py");
            if file.exists()
                && let Some(id) = paths.intern(&file)
                && id != test
            {
                chain.push(id);
                modules.insert(id);
            }
            if dir == top || !dir.starts_with(top) {
                break;
            }
        }
        chain.reverse();
        chains.push((test, chain));
    }
    let mut names: Vec<_> = modules.iter().map(|id| paths.rel(*id)).collect();
    sort_utf16(&mut names);
    let sorted: Vec<_> = names.iter().map(|name| opts.root.join(name)).collect();
    let search = search_path(opts, &sorted);
    table.reset();
    table.reach(paths, &search, modules.into_iter().collect());
    (chains, search)
}
