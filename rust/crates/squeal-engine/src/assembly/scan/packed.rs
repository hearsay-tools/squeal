//! The walks of a worktree at rest. Thousands of test files name mostly the
//! same modules, and a live walk spells each of them out: 450 MB for 2,550
//! files that share 570 modules. Nobody reads them during a pause, so every
//! name and module is kept once there, and a walk holds their numbers.
use super::*;
use squeal_json::JsString;
use squeal_keys::packages::{PackageImport, RunnerPackages};
use squeal_wire::runner::FileImports;
use std::hash::Hash;

type Ids = Box<[u32]>;

struct Table<T> {
    ids: HashMap<T, u32>,
}

impl<T> Default for Table<T> {
    fn default() -> Self {
        Self {
            ids: HashMap::new(),
        }
    }
}

impl<T: Hash + Eq> Table<T> {
    fn id(&mut self, value: T) -> u32 {
        let next = u32::try_from(self.ids.len()).expect("fewer than 2^32 names");
        *self.ids.entry(value).or_insert(next)
    }
    fn all(&mut self, values: Vec<T>) -> Ids {
        values.into_iter().map(|v| self.id(v)).collect()
    }
    fn close(self) -> Box<[T]> {
        let mut all: Vec<_> = self.ids.into_iter().collect();
        all.sort_unstable_by_key(|(_, id)| *id);
        all.into_iter().map(|(value, _)| value).collect()
    }
}

#[derive(PartialEq, Eq, Hash)]
struct Module {
    path: u32,
    sha1: u32,
    static_paths: Ids,
    dynamic: Ids,
}

#[derive(PartialEq, Eq, Hash)]
struct Import {
    from: u32,
    name: JsString,
    manifest: bool,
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
}

#[derive(Default)]
pub(super) struct Packed {
    names: Box<[String]>,
    modules: Box<[Module]>,
    packages: Box<[Import]>,
    walks: Box<[Walk]>,
}

impl Packed {
    /// Takes the walks one by one, so both forms never exist in full. A walk
    /// with globs does not outlive its session (`Part::forget_globs`).
    pub(super) fn new(walks: impl Iterator<Item = Closure>) -> Self {
        let mut names = Table::default();
        let mut modules = Table::default();
        let mut packages = Table::default();
        let walks = walks
            .map(|c| {
                debug_assert!(c.globs.is_none());
                let paths = names.all(c.paths);
                let imports = c.imports.map(|list| {
                    list.into_iter()
                        .map(|i| {
                            let module = Module {
                                static_paths: names.all(i.static_paths),
                                dynamic: names.all(i.dynamic),
                                path: names.id(i.path),
                                sha1: names.id(i.sha1),
                            };
                            modules.id(module)
                        })
                        .collect()
                });
                Walk {
                    file: c.test_file,
                    paths,
                    imports,
                    packages: c.packages.map(|p| {
                        let builtins = names.all(p.builtins);
                        let mut ids = |list: Vec<PackageImport>| -> Ids {
                            list.into_iter()
                                .map(|i| {
                                    packages.id(Import {
                                        from: names.id(i.from),
                                        name: i.name,
                                        manifest: i.manifest,
                                    })
                                })
                                .collect()
                        };
                        Packages {
                            imports: ids(p.imports),
                            runner: ids(p.runner),
                            builtins,
                        }
                    }),
                }
            })
            .collect();
        Self {
            names: names.close(),
            modules: modules.close(),
            packages: packages.close(),
            walks,
        }
    }

    pub(super) fn open(self) -> impl Iterator<Item = Closure> {
        let Self {
            names,
            modules,
            packages,
            walks,
        } = self;
        walks.into_iter().map(move |w| {
            let name = |id: u32| names[id as usize].clone();
            let all = |ids: &Ids| ids.iter().map(|&id| name(id)).collect::<Vec<_>>();
            let from = |ids: &Ids| {
                let import = |&id: &u32| {
                    let i = &packages[id as usize];
                    PackageImport {
                        from: name(i.from),
                        name: i.name.clone(),
                        manifest: i.manifest,
                    }
                };
                ids.iter().map(import).collect()
            };
            let module = |&id: &u32| {
                let m = &modules[id as usize];
                FileImports {
                    path: name(m.path),
                    sha1: name(m.sha1),
                    static_paths: all(&m.static_paths),
                    dynamic: all(&m.dynamic),
                }
            };
            Closure {
                test_file: w.file,
                paths: all(&w.paths),
                packages: w.packages.map(|p| RunnerPackages {
                    imports: from(&p.imports),
                    builtins: all(&p.builtins),
                    runner: from(&p.runner),
                }),
                imports: w.imports.map(|ids| ids.iter().map(module).collect()),
                globs: None,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(file: &str, shared: &str) -> Closure {
        let import = |name: &str, manifest| PackageImport {
            from: "src".into(),
            name: name.into(),
            manifest,
        };
        let module = |path: &str, to: &[&str]| FileImports {
            path: path.into(),
            sha1: format!("{path}-bytes"),
            static_paths: to.iter().map(|s| (*s).into()).collect(),
            dynamic: vec!["later.ts".into()],
        };
        Closure {
            test_file: TestFileRef {
                project: "p".into(),
                path: file.into(),
            },
            paths: vec![file.into(), shared.into(), "later.ts".into()],
            packages: Some(RunnerPackages {
                imports: vec![import("a", false), import("a", true)],
                builtins: vec!["fs".into()],
                runner: vec![import("vitest", false)],
            }),
            imports: Some(vec![module(file, &[shared]), module(shared, &[])]),
            globs: None,
        }
    }

    #[test]
    fn walks_come_back_as_they_were_and_share_what_they_have_in_common() {
        let walks = || {
            let mut bare = walk("c.test.ts", "n.ts");
            bare.packages = None;
            bare.imports = Some(Vec::new());
            [walk("a.test.ts", "m.ts"), walk("b.test.ts", "m.ts"), bare]
        };
        let packed = Packed::new(walks().into_iter());
        // Two test files and the module both of them import.
        assert_eq!(packed.modules.len(), 3);
        assert_eq!(packed.packages.len(), 3);
        let back: Vec<_> = packed.open().collect();
        assert_eq!(format!("{back:?}"), format!("{:?}", walks()));
    }
}
