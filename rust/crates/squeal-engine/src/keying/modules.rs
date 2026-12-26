//! The rows of the import graphs in the keys. Most test files reach the same
//! modules, so each row is held once and a graph is a list of pointers to
//! rows (032-890).
use crate::{paths::PathId, revision::Ledger};
use squeal_wire::runner::FileImports;
use std::{
    collections::{HashMap, HashSet},
    io,
    sync::Arc,
};

/// One module and what it imports.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Imports {
    pub path: PathId,
    pub static_paths: Vec<PathId>,
    pub dynamic: Vec<PathId>,
}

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
    seen: HashMap<*const FileImports, (&'a FileImports, Arc<Imports>)>,
}

impl Modules {
    pub fn rows<'a>(&mut self) -> Rows<'_, 'a> {
        if self.rows.len() > 2 * self.used.max(FEW) {
            self.rows.retain(|row| Arc::strong_count(row) > 1);
            self.used = self.rows.len();
        }
        Rows {
            modules: self,
            seen: HashMap::new(),
        }
    }
}

impl<'a> Rows<'_, 'a> {
    /// Edge targets are graph metadata, not extra segments.
    pub fn graph(
        &mut self,
        ledger: &mut Ledger,
        imports: &'a Option<Vec<Arc<FileImports>>>,
    ) -> io::Result<Option<Vec<Arc<Imports>>>> {
        let Some(imports) = imports else {
            return Ok(None);
        };
        let rows = imports.iter().map(|module| self.row(ledger, module));
        rows.collect::<io::Result<_>>().map(Some)
    }

    fn row(&mut self, ledger: &mut Ledger, module: &'a FileImports) -> io::Result<Arc<Imports>> {
        if let Some((_, row)) = self.seen.get(&std::ptr::from_ref(module)) {
            return Ok(row.clone());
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
        self.seen.insert(module, (module, row.clone()));
        Ok(row)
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

    #[test]
    fn graphs_share_the_row_of_a_module() {
        let (mut ledger, mut modules) = (Ledger::default(), Modules::default());
        let shared = module("b", "c");
        let one = Some(vec![module("a1", "b"), shared.clone()]);
        // The runner may name an equal module again, as after a rest.
        let two = Some(vec![module("a2", "b"), shared, module("b", "c")]);
        let mut rows = modules.rows();
        let one = rows.graph(&mut ledger, &one).unwrap().unwrap();
        let two = rows.graph(&mut ledger, &two).unwrap().unwrap();
        assert!(Arc::ptr_eq(&one[1], &two[1]));
        assert!(Arc::ptr_eq(&one[1], &two[2]));
        assert_ne!(one[0], two[0]);

        // So does the next attempt, and a module that changed gets its own row.
        let next = Some(vec![module("b", "c"), module("b", "d")]);
        let next = modules.rows().graph(&mut ledger, &next).unwrap().unwrap();
        assert!(Arc::ptr_eq(&one[1], &next[0]));
        assert_ne!(next[0], next[1]);
        assert_eq!(modules.rows().graph(&mut ledger, &None).unwrap(), None);
    }

    #[test]
    fn a_row_that_no_key_holds_is_dropped() {
        let (mut ledger, mut modules) = (Ledger::default(), Modules::default());
        let all = Some(
            (0..=2 * FEW)
                .map(|i| module(&i.to_string(), "x"))
                .collect::<Vec<_>>(),
        );
        let mut held = modules.rows().graph(&mut ledger, &all).unwrap().unwrap();
        held.truncate(3);
        assert_eq!(modules.rows.len(), 2 * FEW + 1);
        modules.rows();
        assert_eq!(modules.rows.len(), 3);
        assert!(held.iter().all(|row| modules.rows.contains(row)));
    }
}
