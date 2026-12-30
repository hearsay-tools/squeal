//! The walks of a worktree at rest. Thousands of test files name mostly the
//! same modules, and a live walk points to each of them: 40 MB for 2,920 files
//! with 550 modules each. Nobody reads them during a pause, so a walk there
//! holds only small numbers.
use super::*;
use squeal_keys::packages::{PackageImport, RunnerPackages};
use squeal_wire::runner::FileImports;
use std::{hash::Hash, sync::Arc};

type Ids = Box<[u32]>;

fn number(len: usize) -> u32 {
    u32::try_from(len).expect("fewer than 2^32 names")
}

/// Equal values, once each.
struct Table<T>(HashMap<T, u32>);

impl<T: Hash + Eq> Table<T> {
    fn all(&mut self, values: Vec<T>) -> Ids {
        let id = |value| {
            let next = number(self.0.len());
            *self.0.entry(value).or_insert(next)
        };
        values.into_iter().map(id).collect()
    }
    fn close(self) -> Box<[T]> {
        let mut all: Vec<_> = self.0.into_iter().collect();
        all.sort_unstable_by_key(|(_, id)| *id);
        all.into_iter().map(|(value, _)| value).collect()
    }
}

/// What the walks share already, by its place in memory (`runner::Shared`).
struct Pieces<T: ?Sized> {
    ids: HashMap<*const (), u32>,
    all: Vec<Arc<T>>,
}

impl<T: ?Sized> Default for Pieces<T> {
    fn default() -> Self {
        Self {
            ids: HashMap::new(),
            all: Vec::new(),
        }
    }
}

impl<T: ?Sized> Pieces<T> {
    fn all(&mut self, pieces: Vec<Arc<T>>) -> Ids {
        let id = |piece: Arc<T>| {
            let next = number(self.all.len());
            let id = *self.ids.entry(Arc::as_ptr(&piece).cast()).or_insert(next);
            if id == next {
                self.all.push(piece); // Its place stays taken.
            }
            id
        };
        pieces.into_iter().map(id).collect()
    }
}

struct Packages {
    imports: Ids,
    builtins: Ids,
    runner: Ids,
}

struct Walk {
    file: TestFileRef,
    paths: Ids,
    packages: Option<Packages>,
    imports: Option<Ids>,
    own_walk: bool,
}

#[derive(Default)]
pub(super) struct Packed {
    names: Vec<Arc<str>>,
    modules: Vec<Arc<FileImports>>,
    builtins: Box<[String]>,
    packages: Box<[PackageImport]>,
    walks: Box<[Walk]>,
}

impl Packed {
    /// Takes the walks one by one, so both forms never exist in full. A walk
    /// with globs does not outlive its session (`Part::forget_globs`).
    pub(super) fn new(walks: impl Iterator<Item = Closure>) -> Self {
        let mut names = Pieces::default();
        let mut modules = Pieces::default();
        let mut builtins = Table(HashMap::new());
        let mut packages = Table(HashMap::new());
        let walks = walks
            .map(|c| {
                debug_assert!(c.globs.is_none());
                Walk {
                    file: c.test_file,
                    own_walk: c.own_walk,
                    paths: names.all(c.paths),
                    imports: c.imports.map(|list| modules.all(list)),
                    packages: c.packages.map(|p| Packages {
                        imports: packages.all(p.imports),
                        runner: packages.all(p.runner),
                        builtins: builtins.all(p.builtins),
                    }),
                }
            })
            .collect();
        Self {
            names: names.all,
            modules: modules.all,
            builtins: builtins.close(),
            packages: packages.close(),
            walks,
        }
    }

    pub(super) fn open(self) -> impl Iterator<Item = Closure> {
        fn all<T: Clone, L: FromIterator<T>>(from: &[T], ids: &Ids) -> L {
            ids.iter().map(|&id| from[id as usize].clone()).collect()
        }
        let Self {
            names,
            modules,
            builtins,
            packages,
            walks,
        } = self;
        walks.into_iter().map(move |w| Closure {
            test_file: w.file,
            paths: all(&names, &w.paths),
            packages: w.packages.map(|p| RunnerPackages {
                imports: all(&packages, &p.imports),
                builtins: all(&builtins, &p.builtins),
                runner: all(&packages, &p.runner),
            }),
            imports: w.imports.map(|ids| all(&modules, &ids)),
            globs: None,
            own_walk: w.own_walk,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use squeal_json::{array, object};
    use squeal_wire::runner::Shared;

    fn walk(table: &Shared, file: &str, shared: &str) -> Closure {
        let import = |name: &str, manifest| PackageImport {
            from: "src".into(),
            name: name.into(),
            manifest,
        };
        let module = |path: &str, to: &[&str]| {
            let to = Value::from(to.to_vec());
            object! {"path"=>path,"sha1"=>format!("{path}-bytes"),"static"=>to,"dynamic"=>array!["later.ts"]}
        };
        let modules = array![module(file, &[shared]), module(shared, &[])];
        Closure {
            test_file: TestFileRef {
                project: "p".into(),
                path: file.into(),
            },
            paths: table.names([file, shared, "later.ts"]),
            packages: Some(RunnerPackages {
                imports: vec![import("a", false), import("a", true)],
                builtins: vec!["fs".into()],
                runner: vec![import("vitest", false)],
            }),
            imports: Some(table.imports(&modules).unwrap()),
            globs: None,
            own_walk: true,
        }
    }

    #[test]
    fn walks_come_back_as_they_were_and_share_what_they_have_in_common() {
        let table = Shared::default();
        let walk = |file, shared| walk(&table, file, shared);
        let walks = || {
            let mut bare = walk("c.test.ts", "n.ts");
            bare.packages = None;
            bare.imports = Some(vec![]);
            bare.own_walk = false;
            [walk("a.test.ts", "m.ts"), walk("b.test.ts", "m.ts"), bare]
        };
        let packed = Packed::new(walks().into_iter());
        // Two test files and the module both of them import.
        assert_eq!(packed.modules.len(), 3);
        assert_eq!(packed.packages.len(), 3);
        assert_eq!(packed.names.len(), 6);
        let back: Vec<_> = packed.open().collect();
        assert_eq!(format!("{back:?}"), format!("{:?}", walks()));
    }
}
