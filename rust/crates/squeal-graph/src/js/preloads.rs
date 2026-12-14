use super::{
    Graph, LoaderChain, RunnerPackages,
    modules::ModuleTable,
    packages::package,
    paths::{Id, relative},
    resolver::{Batch, installed},
};
use squeal_json::quote;
use std::collections::HashSet;
use std::path::Path;

pub const INPUTS_HINT: &str = "declare it in the top-level \"inputs\" of squeal.config.json (a list of globs for every test file, or a map from a test-file glob to globs)";

#[derive(Default)]
pub(super) struct Preloads {
    pub roots: Vec<Id>,
    pub extra: Vec<Id>,
    pub incomplete: Vec<String>,
    outside: Vec<String>,
}

impl Preloads {
    pub fn resolve(
        table: &mut ModuleTable,
        cwd: &Path,
        chain: &LoaderChain,
        batch: &mut Batch,
    ) -> Self {
        let mut out = Self::default();
        let root = &table.root;
        for preload in &chain.preloads {
            let name = &preload.specifier;
            let found = batch.resolve(cwd, name, preload.require);
            if found.target.is_none() {
                out.incomplete
                    .push(format!("preload {} does not resolve", quote(name)));
            }
            if let Some(path) = found.target
                && (preload.path || (path.starts_with(root) && !installed(&path)))
            {
                out.roots.push(table.paths.at(root, &path));
            } else if !preload.path {
                out.outside.push(name.clone());
            }
            out.extra.extend(
                found
                    .reads
                    .iter()
                    .chain(&found.candidates)
                    .map(|p| table.paths.at(root, p)),
            );
        }
        out
    }
}

impl Graph {
    /// Preload dependencies plus loader packages looked up from the project cwd.
    pub fn environment_packages(&self) -> RunnerPackages {
        let mut set = self.collect(&self.current().preload);
        let cwd = relative(&self.root, &self.cwd);
        let mut runner = Vec::new();
        let loaders = self
            .preloads
            .outside
            .iter()
            .chain(&self.chain.unrecognized)
            .map(String::as_str);
        for name in loaders.chain(self.chain.tsx.then_some("tsx")) {
            if !cwd.starts_with("..")
                && let Some(entry) = package(&cwd, name)
            {
                runner.push(entry);
            } else {
                set.add(&[], &["module".into()]);
            }
        }
        set.finish(runner)
    }

    pub fn preload_notes(&self) -> Vec<String> {
        let mut notes: Vec<_> = self
            .preloads
            .outside
            .iter()
            .map(|s| self.loader_note(s))
            .collect();
        for &root in &self.preloads.roots {
            let mut seen = HashSet::from([root]);
            let mut stack = vec![root];
            while let Some(file) = stack.pop() {
                if self.table.imports_module(file) {
                    let through = if file == root {
                        String::new()
                    } else {
                        format!(" through {}", quote(self.table.paths.name(file)))
                    };
                    let name = quote(self.table.paths.name(root));
                    let rules = self.rules();
                    notes.push(format!("node-test: preload {name} imports node:module{through} and may register module hooks; Squeal does not record in Node's loader thread, so what the hooks load enters no key; {INPUTS_HINT}; resolving with {rules} rules"));
                    break;
                }
                stack.extend(
                    self.table.nodes[&file]
                        .deps
                        .iter()
                        .filter(|&&id| seen.insert(id)),
                );
            }
        }
        notes
    }
    fn rules(&self) -> &'static str {
        if self.chain.tsx {
            "tsx's"
        } else {
            "Node's own"
        }
    }
    fn loader_note(&self, name: &str) -> String {
        format!(
            "node-test: unrecognized loader {} in argv or NODE_OPTIONS; resolving with {} rules",
            quote(name),
            self.rules()
        )
    }
    pub fn notes(&self) -> Vec<String> {
        let mut notes: Vec<_> = self
            .chain
            .unrecognized
            .iter()
            .map(|s| self.loader_note(s))
            .collect();
        notes.extend(self.preload_notes());
        for (js, ts) in self.pairs() {
            notes.push(format!("node-test: {} and {} both exist; tsx loads either one depending on the importer, Squeal assumes {} (unsupported layout)",quote(&js),quote(&ts),quote(&ts)));
        }
        notes
    }
}
