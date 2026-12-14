use super::{
    AffectedPaths, FileImports, Graph, RunnerPackages, StaticClosure, TestFileClosure,
    closures::Bits, packages::PackageSet,
};
use squeal_keys::js::{compare_utf16, sort_utf16};
use std::collections::{HashMap, HashSet};

impl Graph {
    fn test(&self, file: &str) -> Result<&Bits, String> {
        self.table
            .paths
            .get(file)
            .and_then(|id| self.current().tests.get(&id))
            .map(AsRef::as_ref)
            .ok_or_else(|| format!("node-test graph: {file} is not a test file of this project"))
    }
    fn reasons(&self, bits: &Bits) -> Vec<String> {
        let mut reasons: Vec<_> = self
            .current()
            .members(bits)
            .filter_map(|id| self.table.nodes.get(&id))
            .flat_map(|node| node.incomplete.iter().cloned())
            .collect();
        sort_utf16(&mut reasons);
        reasons.dedup();
        reasons
    }
    fn present<T>(
        &self,
        test_file: T,
        bits: &Bits,
        mut incomplete: Vec<String>,
    ) -> StaticClosure<T> {
        incomplete.extend(self.reasons(bits));
        let paths = self
            .current()
            .members(bits)
            .map(|id| self.table.paths.name(id).to_owned())
            .collect();
        StaticClosure {
            test_file,
            paths,
            complete: incomplete.is_empty(),
            incomplete,
        }
    }
    pub fn closure(&self, file: &str) -> Result<TestFileClosure, String> {
        Ok(self.present(file.to_owned(), self.test(file)?, vec![]))
    }
    pub fn preload_closure(&self) -> StaticClosure {
        self.present(
            (),
            &self.current().preload,
            self.preloads.incomplete.clone(),
        )
    }
    pub fn incomplete_closures(&self) -> Vec<(String, Vec<String>)> {
        self.tests
            .iter()
            .filter_map(|id| {
                let reasons = self.reasons(&self.current().tests[id]);
                (!reasons.is_empty()).then(|| (self.table.paths.name(*id).to_owned(), reasons))
            })
            .collect()
    }
    pub fn affected(&self, changed: &[&str]) -> AffectedPaths {
        let index = self.current();
        let mut direct = HashSet::new();
        let mut transitive = HashSet::new();
        for id in changed.iter().filter_map(|path| self.table.paths.get(path)) {
            if index.tests.contains_key(&id) {
                direct.insert(id);
            }
            if index.in_preload(id) {
                transitive.extend(&self.tests);
            }
            for i in index.holders(id) {
                let file = self.tests[i];
                if self.table.nodes[&file].one_hop(id) {
                    direct.insert(file);
                } else {
                    transitive.insert(file);
                }
            }
        }
        transitive.retain(|file| !direct.contains(file));
        AffectedPaths {
            direct: self.table.paths.sorted(direct),
            transitive: self.table.paths.sorted(transitive),
        }
    }
    pub(super) fn collect(&self, bits: &Bits) -> PackageSet {
        let mut set = PackageSet::default();
        for id in self.current().members(bits) {
            if let Some(node) = self.table.nodes.get(&id) {
                set.add(&node.packages, &node.builtins);
            }
        }
        set
    }
    pub fn packages(&self, file: &str) -> Result<RunnerPackages, String> {
        Ok(self.collect(self.test(file)?).finish(vec![]))
    }
    /// A walk includes only parsed modules. Absent probes and manifests
    /// participate in keys, not in the module's direct import lists.
    pub fn imports_of(&self, file: &str) -> Vec<FileImports> {
        let Ok(bits) = self.test(file) else {
            return vec![];
        };
        let paths = &self.table.paths;
        self.current()
            .members(bits)
            .filter_map(|id| {
                let node = self.table.nodes.get(&id)?;
                Some(FileImports {
                    path: paths.name(id).into(),
                    sha1: self.table.sha1(id)?.into(),
                    static_paths: paths.sorted(node.statics.iter().copied()),
                    dynamic: paths.sorted(
                        node.deps
                            .iter()
                            .copied()
                            .filter(|id| !node.statics.contains(id)),
                    ),
                })
            })
            .collect()
    }
    pub fn pairs(&self) -> Vec<(String, String)> {
        let mut pairs = HashMap::new();
        for id in &self.current().paths {
            if let Some(node) = self.table.nodes.get(id) {
                for &(js, ts) in &node.pairs {
                    pairs.insert(
                        self.table.paths.name(js).to_owned(),
                        self.table.paths.name(ts).to_owned(),
                    );
                }
            }
        }
        let mut result: Vec<_> = pairs.into_iter().collect();
        result.sort_unstable_by(|a, b| compare_utf16(&a.0, &b.0));
        result
    }
}
