//! Closures as bitsets over sorted relative paths. Compute a single closure
//! per cycle, then keep just the roots and the inverse path-to-tests index.
use super::{modules::ModuleTable, paths::Id, preloads::Preloads};
use squeal_keys::js::compare_utf16;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

pub(super) struct Bits(Vec<u64>);
impl Bits {
    fn new(len: usize) -> Self {
        Self(vec![0; len.div_ceil(64)])
    }
    fn insert(&mut self, rank: usize) {
        self.0[rank / 64] |= 1 << (rank % 64);
    }
    fn contains(&self, rank: usize) -> bool {
        self.0[rank / 64] & (1 << (rank % 64)) != 0
    }
    fn union(&mut self, other: &Self) {
        for (word, bits) in self.0.iter_mut().zip(&other.0) {
            *word |= bits;
        }
    }
    fn ranks(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().enumerate().flat_map(|(i, &word)| {
            let mut word = word;
            std::iter::from_fn(move || {
                if word == 0 {
                    return None;
                }
                let bit = word.trailing_zeros() as usize;
                word &= word - 1;
                Some(i * 64 + bit)
            })
        })
    }
}

pub(super) struct ClosureIndex {
    pub paths: Vec<Id>,
    rank: HashMap<Id, usize>,
    pub tests: HashMap<Id, Arc<Bits>>,
    pub preload: Bits,
    reverse: Vec<Bits>,
}

impl ClosureIndex {
    pub fn new(table: &ModuleTable, tests: &[Id], preloads: &Preloads) -> Self {
        let mut modules = HashSet::new();
        let mut pending = tests.to_vec();
        pending.extend(&preloads.roots);
        let mut all: HashSet<_> = preloads.extra.iter().copied().collect();
        while let Some(file) = pending.pop() {
            if !modules.insert(file) {
                continue;
            }
            let node = &table.nodes[&file];
            pending.extend(&node.deps);
            all.insert(file);
            all.extend(node.paths());
        }
        let mut paths: Vec<_> = all.into_iter().collect();
        paths.sort_unstable_by(|&a, &b| compare_utf16(table.paths.name(a), table.paths.name(b)));
        let rank: HashMap<_, _> = paths.iter().enumerate().map(|(i, &id)| (id, i)).collect();
        let closures = close(table, modules, &rank);
        let mut preload = Bits::new(paths.len());
        for root in &preloads.roots {
            preload.union(&closures[root]);
        }
        for path in &preloads.extra {
            preload.insert(rank[path]);
        }
        let mut reverse: Vec<_> = (0..paths.len()).map(|_| Bits::new(tests.len())).collect();
        let tests = tests
            .iter()
            .enumerate()
            .map(|(i, &id)| {
                let bits = &closures[&id];
                for r in bits.ranks() {
                    reverse[r].insert(i);
                }
                (id, Arc::clone(bits))
            })
            .collect();
        Self {
            paths,
            rank,
            tests,
            preload,
            reverse,
        }
    }
    pub fn members<'a>(&'a self, bits: &'a Bits) -> impl Iterator<Item = Id> + 'a {
        bits.ranks().map(|rank| self.paths[rank])
    }
    pub fn holders(&self, id: Id) -> impl Iterator<Item = usize> + '_ {
        self.rank
            .get(&id)
            .into_iter()
            .flat_map(|&r| self.reverse[r].ranks())
    }
    pub fn in_preload(&self, id: Id) -> bool {
        self.rank
            .get(&id)
            .is_some_and(|&rank| self.preload.contains(rank))
    }
}

/// Iterative Tarjan. At component exit every outgoing edge is either internal
/// or already closed. No recursion on the depth of the import tree.
fn close(
    table: &ModuleTable,
    modules: HashSet<Id>,
    rank: &HashMap<Id, usize>,
) -> HashMap<Id, Arc<Bits>> {
    let mut closed = HashMap::new();
    let mut order = HashMap::new();
    let mut low = HashMap::new();
    let mut stack = Vec::new();
    for root in modules {
        if order.contains_key(&root) {
            continue;
        }
        let mut frames = vec![(root, 0)];
        while let Some((file, next)) = frames.pop() {
            if next == 0 {
                let index = order.len();
                order.insert(file, index);
                low.insert(file, index);
                stack.push(file);
            }
            if let Some(&dep) = table.nodes[&file].deps.get(next) {
                frames.push((file, next + 1));
                if let Some(&index) = order.get(&dep) {
                    if !closed.contains_key(&dep) {
                        low.insert(file, low[&file].min(index));
                    }
                } else {
                    frames.push((dep, 0));
                }
                continue;
            }
            if let Some(&(parent, _)) = frames.last() {
                low.insert(parent, low[&parent].min(low[&file]));
            }
            if low[&file] != order[&file] {
                continue;
            }
            let mut bits = Bits::new(rank.len());
            let mut start = stack.len();
            loop {
                start -= 1;
                let id = stack[start];
                bits.insert(rank[&id]);
                let node = &table.nodes[&id];
                for path in node.paths() {
                    bits.insert(rank[&path]);
                }
                for dep in &node.deps {
                    if let Some(other) = closed.get(dep) {
                        bits.union(Arc::as_ref(other));
                    }
                }
                if id == file {
                    break;
                }
            }
            let bits = Arc::new(bits);
            for id in stack.drain(start..) {
                closed.insert(id, Arc::clone(&bits));
            }
        }
    }
    closed
}
