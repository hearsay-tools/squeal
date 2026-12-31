//! The rows of the import graphs in the keys. Most test files reach the same
//! modules, so each row is held once and a graph is a list of pointers to
//! rows (032-890).
use super::ids::IdMap;
use crate::{paths::PathId, revision::Ledger};
use squeal_wire::runner::FileImports;
use std::{collections::HashSet, io, sync::Arc};

/// One module and what it imports.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Imports {
    pub path: PathId,
    pub static_paths: Vec<PathId>,
    pub dynamic: Vec<PathId>,
}

/// The rows of one walk, in its order.
pub(super) type Graph = Arc<[Arc<Imports>]>;

/// Modules that no walk before had, and where their files are.
pub(super) type First<'a> = Vec<(&'a FileImports, PathId)>;

/// Below this number of rows, a look for unused ones is not worth it.
const FEW: usize = 1024;

/// Every row that a key of this engine holds.
#[derive(Default)]
pub(super) struct Modules {
    rows: HashSet<Arc<Imports>>,
    /// How many rows were in use at the last look.
    used: usize,
}

/// The rows for one attempt.
pub(super) struct Rows<'m, 'a> {
    modules: &'m mut Modules,
    /// The runner's modules that this attempt has seen, by address: test files
    /// share those as well. The borrow keeps an address from being used again.
    seen: IdMap<*const FileImports, u32>,
    all: Vec<(&'a FileImports, Arc<Imports>)>,
}

/// Which modules of an attempt one project has, by their place in `Rows::all`.
#[derive(Default)]
pub(super) struct Known(Vec<bool>);

impl Modules {
    pub fn rows<'a>(&mut self) -> Rows<'_, 'a> {
        if self.rows.len() > 2 * self.used.max(FEW) {
            self.rows.retain(|row| Arc::strong_count(row) > 1);
            self.used = self.rows.len();
        }
        Rows {
            modules: self,
            seen: IdMap::default(),
            all: vec![],
        }
    }
}

impl<'a> Rows<'_, 'a> {
    /// Edge targets are graph metadata, not extra segments. If `prior` has the
    /// same rows it is the answer: a new list counts each of them up, and down
    /// again when it goes. The second answer is the modules that no graph with
    /// this `known` had before.
    pub fn graph(
        &mut self,
        ledger: &mut Ledger,
        imports: &'a Option<Vec<Arc<FileImports>>>,
        prior: Option<&Graph>,
        known: &mut Known,
    ) -> io::Result<(Option<Graph>, First<'a>)> {
        let Some(imports) = imports else {
            return Ok((None, vec![]));
        };
        let mut new = vec![];
        let mut same = prior.filter(|prior| prior.len() == imports.len());
        for (i, module) in imports.iter().enumerate() {
            let at = self.row(ledger, module)?;
            let row = &self.all[at].1;
            if known.0.len() <= at {
                known.0.resize(at + 1, false);
            }
            if !std::mem::replace(&mut known.0[at], true) {
                new.push((&**module, row.path));
            }
            // An equal row is the same one, as long as anybody holds it.
            same = same.filter(|prior| Arc::ptr_eq(&prior[i], row));
        }
        let graph = same.cloned().unwrap_or_else(|| {
            let row = |module: &Arc<FileImports>| self.seen[&Arc::as_ptr(module)] as usize;
            let rows = imports.iter().map(|m| self.all[row(m)].1.clone());
            rows.collect()
        });
        Ok((Some(graph), new))
    }

    /// Its place in `all`.
    fn row(&mut self, ledger: &mut Ledger, module: &'a FileImports) -> io::Result<usize> {
        if let Some(&at) = self.seen.get(&std::ptr::from_ref(module)) {
            return Ok(at as usize);
        }
        let mut ids = |names: &[Arc<str>]| {
            names
                .iter()
                .map(|p| ledger.intern(p.as_bytes()))
                .collect::<io::Result<Vec<_>>>()
        };
        let row = Imports {
            static_paths: ids(&module.static_paths)?,
            dynamic: ids(&module.dynamic)?,
            path: ids(std::slice::from_ref(&module.path))?[0],
        };
        let rows = &mut self.modules.rows;
        let row = rows.get(&row).cloned().unwrap_or_else(|| {
            let row = Arc::new(row);
            rows.insert(row.clone());
            row
        });
        let at = self.all.len();
        self.seen
            .insert(module, u32::try_from(at).map_err(io::Error::other)?);
        self.all.push((module, row));
        Ok(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module(path: &str, target: &str) -> Arc<FileImports> {
        Arc::new(FileImports {
            path: path.into(),
            sha1: "s".into(),
            static_paths: vec![target.into()],
            dynamic: vec![],
        })
    }

    fn graph(
        modules: &mut Modules,
        ledger: &mut Ledger,
        of: &Option<Vec<Arc<FileImports>>>,
    ) -> Graph {
        let mut rows = modules.rows();
        rows.graph(ledger, of, None, &mut Known::default())
            .unwrap()
            .0
            .unwrap()
    }

    #[test]
    fn graphs_share_the_row_of_a_module() {
        let (mut ledger, mut modules) = (Ledger::default(), Modules::default());
        let shared = module("b", "c");
        let one = Some(vec![module("a1", "b"), shared.clone()]);
        // The runner may name an equal module again, as after a rest.
        let two = Some(vec![module("a2", "b"), shared, module("b", "c")]);
        let mut rows = modules.rows();
        let mut known = Known::default();
        let mut of = |walk| rows.graph(&mut ledger, walk, None, &mut known).unwrap();
        let ((one, first), (two, second)) = (of(&one), of(&two));
        let (one, two) = (one.unwrap(), two.unwrap());
        // `b` twice: the runner made the other one anew, with bytes of its own.
        let paths = |new: First<'_>| new.iter().map(|m| m.0.path.to_string()).collect::<Vec<_>>();
        assert_eq!(
            (paths(first), paths(second)),
            (vec!["a1".into(), "b".into()], vec!["a2".into(), "b".into()])
        );
        assert!(Arc::ptr_eq(&one[1], &two[1]));
        assert!(Arc::ptr_eq(&one[1], &two[2]));
        assert_ne!(one[0], two[0]);

        // So does the next attempt, and a module that changed gets its own row.
        let next = Some(vec![module("b", "c"), module("b", "d")]);
        let next = graph(&mut modules, &mut ledger, &next);
        assert!(Arc::ptr_eq(&one[1], &next[0]));
        assert_ne!(next[0], next[1]);
        let mut rows = modules.rows();
        let none = rows.graph(&mut ledger, &None, Some(&next), &mut Known::default());
        assert_eq!(none.unwrap(), (None, vec![]));
    }

    #[test]
    fn a_walk_with_the_rows_of_before_gets_their_list() {
        let (mut ledger, mut modules) = (Ledger::default(), Modules::default());
        let walk = |last: &str| Some(vec![module("a", "b"), module("b", last)]);
        let (same, moved) = (walk("c"), walk("d"));
        let before = graph(&mut modules, &mut ledger, &same);
        let short = Some(vec![module("a", "b")]);
        let twice = Some(vec![module("a", "b"), module("b", "c"), module("b", "c")]);
        for (walk, kept) in [
            (&same, true),
            (&moved, false),
            (&short, false),
            (&twice, false),
        ] {
            let wanted = graph(&mut modules, &mut ledger, walk);
            let mut rows = modules.rows();
            let got = rows.graph(&mut ledger, walk, Some(&before), &mut Known::default());
            let got = got.unwrap().0.unwrap();
            assert_eq!((Arc::ptr_eq(&got, &before), &got), (kept, &wanted));
        }
    }

    #[test]
    fn a_row_that_no_key_holds_is_dropped() {
        let (mut ledger, mut modules) = (Ledger::default(), Modules::default());
        let all = Some(
            (0..=2 * FEW)
                .map(|i| module(&i.to_string(), "x"))
                .collect::<Vec<_>>(),
        );
        let mut held = graph(&mut modules, &mut ledger, &all).to_vec();
        held.truncate(3);
        assert_eq!(modules.rows.len(), 2 * FEW + 1);
        modules.rows();
        assert_eq!(modules.rows.len(), 3);
        assert!(held.iter().all(|row| modules.rows.contains(row)));
    }
}
