use super::{
    modules::Modules,
    paths::{Id, Paths},
};
use squeal_keys::js::sort_utf16;
use std::collections::{HashMap, HashSet};

#[derive(Debug, PartialEq, Eq)]
pub struct StaticClosure {
    /// Real worktree inputs and absent shadowing candidates in UTF-16 order.
    pub paths: Vec<String>,
    pub complete: bool,
    pub incomplete: Vec<String>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct TestFileClosure {
    pub test_file: String,
    pub paths: Vec<String>,
    pub complete: bool,
    pub incomplete: Vec<String>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct AffectedPaths {
    pub direct: Vec<String>,
    pub transitive: Vec<String>,
}

pub(super) struct RawClosure {
    pub members: HashSet<Id>,
    pub incomplete: Vec<String>,
}
impl RawClosure {
    pub fn present(&self, paths: &Paths) -> StaticClosure {
        StaticClosure {
            paths: paths.sorted(self.members.iter().copied()),
            complete: self.incomplete.is_empty(),
            incomplete: self.incomplete.clone(),
        }
    }
}

/// Visit imports once. A second visit as a pytest root must still follow its
/// plugin declarations, even if an ordinary import reached this file first.
pub(super) fn walk(table: &Modules, roots: impl IntoIterator<Item = Id>) -> RawClosure {
    let mut members = HashSet::new();
    let mut visited = HashSet::new();
    let mut plugins = HashSet::new();
    let mut incomplete = Vec::new();
    let mut todo: Vec<_> = roots.into_iter().map(|id| (id, true)).collect();
    while let Some((id, pytest)) = todo.pop() {
        members.insert(id);
        let Some(node) = table.nodes.get(&id) else {
            continue;
        };
        if visited.insert(id) {
            todo.extend(node.deps.iter().map(|&dep| (dep, false)));
            members.extend(&node.candidates);
            incomplete.extend(node.incomplete.iter().cloned());
        }
        if pytest && plugins.insert(id) {
            todo.extend(node.plugins.iter().map(|&p| (p, true)));
        }
    }
    sort_utf16(&mut incomplete);
    incomplete.dedup();
    RawClosure {
        members,
        incomplete,
    }
}

#[derive(Default)]
pub(super) struct ClosureIndex {
    pub closures: HashMap<Id, RawClosure>,
    pub holders: HashMap<Id, Vec<Id>>,
}
impl ClosureIndex {
    pub fn build(table: &Modules, chains: &[(Id, Vec<Id>)]) -> Self {
        let mut index = Self::default();
        for (file, chain) in chains {
            let closure = walk(table, std::iter::once(*file).chain(chain.iter().copied()));
            for id in &closure.members {
                index.holders.entry(*id).or_default().push(*file);
            }
            index.closures.insert(*file, closure);
        }
        index
    }
}
