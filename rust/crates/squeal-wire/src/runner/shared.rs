//! One copy of what the walks of a session have in common (032-890). Thousands
//! of test files name mostly the same modules: 2,920 walks with every name of
//! their own took 560 MB for each worktree.
use super::observations::{list, string};
use crate::WireError;
use squeal_json::Value;
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, PoisonError},
};

/// A module as a walk found it. Test files with the same one hold one copy.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct FileImports {
    pub path: Arc<str>,
    pub sha1: String,
    pub static_paths: Vec<Arc<str>>,
    pub dynamic: Vec<Arc<str>>,
}

/// It keeps nothing alive for long: a module that no walk holds goes with the
/// next one of its path, a name once the table has grown to twice its size.
#[derive(Clone, Default)]
pub struct Shared(Arc<Mutex<Tables>>);

#[derive(Default)]
struct Tables {
    names: HashSet<Arc<str>>,
    /// How many names there may be before the unused ones go.
    limit: usize,
    /// By path. An edit, or another environment, makes another module of it.
    modules: HashMap<Arc<str>, Vec<Arc<FileImports>>>,
}

const FEW: usize = 1024;

impl Shared {
    fn with<T>(&self, work: impl FnOnce(&mut Tables) -> T) -> T {
        // Every step leaves whole tables, so a panic elsewhere spoils nothing.
        work(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn names<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> Vec<Arc<str>> {
        self.with(|t| names.into_iter().map(|name| t.name(name)).collect())
    }

    pub(super) fn strings(
        &self,
        v: &Value,
        field: &'static str,
    ) -> Result<Vec<Arc<str>>, WireError> {
        self.with(|t| t.strings(v, field))
    }

    /// By path. The runner names them as its reads end, in another order each
    /// time. Without one of their own the graph of a test would be a new one
    /// with every walk, and be packed, stored and compared again (032-1401).
    pub fn imports(&self, v: &Value) -> Result<Vec<Arc<FileImports>>, WireError> {
        let mut modules = self.with(|t| list(v, "imports", |item| t.module(item)))?;
        modules.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(modules)
    }
}

impl Tables {
    fn name(&mut self, name: &str) -> Arc<str> {
        if let Some(known) = self.names.get(name) {
            return known.clone();
        }
        if self.names.len() >= self.limit.max(FEW) {
            self.modules.retain(|_, held| {
                held.retain(|module| Arc::strong_count(module) > 1);
                !held.is_empty()
            });
            self.names.retain(|name| Arc::strong_count(name) > 1);
            self.limit = 2 * self.names.len();
        }
        let name = Arc::<str>::from(name);
        self.names.insert(name.clone());
        name
    }

    fn strings(&mut self, v: &Value, field: &'static str) -> Result<Vec<Arc<str>>, WireError> {
        let name = |s: &Value| {
            s.as_str()
                .map(|s| self.name(s))
                .ok_or(WireError::Invalid(field))
        };
        list(v, field, name)
    }

    fn module(&mut self, item: &Value) -> Result<Arc<FileImports>, WireError> {
        let path = item["path"].as_str();
        let held = path.and_then(|path| self.modules.get(path));
        let same = |module: &&Arc<FileImports>| {
            item["sha1"].as_str() == Some(&module.sha1)
                && spells(&item["static"], &module.static_paths)
                && spells(&item["dynamic"], &module.dynamic)
        };
        if let Some(module) = held.and_then(|held| held.iter().find(same)) {
            return Ok(module.clone());
        }
        let path = path.ok_or(WireError::Invalid("imports.path"))?;
        let module = Arc::new(FileImports {
            path: self.name(path),
            sha1: string(&item["sha1"], "imports.sha1")?,
            static_paths: self.strings(&item["static"], "imports.static")?,
            dynamic: self.strings(&item["dynamic"], "imports.dynamic")?,
        });
        let held = self.modules.entry(module.path.clone()).or_default();
        held.retain(|module| Arc::strong_count(module) > 1);
        held.push(module.clone());
        Ok(module)
    }
}

fn spells(v: &Value, names: &[Arc<str>]) -> bool {
    v.as_array().is_some_and(|v| {
        v.len() == names.len() && v.iter().zip(names).all(|(v, n)| v.as_str() == Some(n))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::{Closure, closure};
    use squeal_json::{array, object};
    use squeal_store::repos::TestFileRef;

    fn walk(shared: &Shared, file: &str, sha1: &str, dynamic: Value) -> Closure {
        let module =
            object! {"path"=>"m.ts","sha1"=>sha1,"static"=>array!["n.ts"],"dynamic"=>dynamic};
        let own = object! {"path"=>file,"sha1"=>"own","static"=>array!["m.ts"],"dynamic"=>array![]};
        let file = TestFileRef::new("app", file);
        let answer = object! {
            "testFile"=>file.json(), "paths"=>array![file.path.as_str(), "m.ts", "n.ts"],
            "imports"=>array![own, module]
        };
        closure(answer, file, shared).unwrap()
    }

    #[test]
    fn walks_hold_one_copy_of_what_they_have_in_common() {
        let shared = Shared::default();
        let a = walk(&shared, "a.test.ts", "1", array![]);
        let b = walk(&shared, "b.test.ts", "1", array![]);
        let of = |c: &Closure| c.imports.as_ref().unwrap()[1].clone();
        assert!(Arc::ptr_eq(&a.paths[2], &b.paths[2]));
        assert!(Arc::ptr_eq(&a.paths[1], &of(&a).path));
        assert!(Arc::ptr_eq(&of(&a), &of(&b)));
        assert_eq!(&*a.paths[0], "a.test.ts");

        // Other bytes, or the same ones with other imports, are another module.
        let edited = walk(&shared, "a.test.ts", "2", array![]);
        assert_eq!((&*of(&edited).sha1, &*of(&b).sha1), ("2", "1"));
        let found = walk(&shared, "a.test.ts", "1", array!["later.ts"]);
        assert_eq!(&*of(&found).dynamic[0], "later.ts");
        assert!(of(&b).dynamic.is_empty());
        assert!(Arc::ptr_eq(&a.paths[2], &of(&found).static_paths[0]));
    }

    #[test]
    fn a_walk_is_the_same_in_whatever_order_its_modules_came() {
        let shared = Shared::default();
        let one = |path: &str| object! {"path"=>path,"sha1"=>"1","static"=>array!["z","a"],"dynamic"=>array![]};
        let of = |names: [&str; 4]| {
            let list = Value::Array(names.map(one).to_vec());
            shared.imports(&list).unwrap()
        };
        let (a, b) = (
            of(["a.test.ts", "b", "é", "a/b"]),
            of(["é", "a/b", "b", "a.test.ts"]),
        );
        assert!(a.iter().zip(&b).all(|(a, b)| Arc::ptr_eq(a, b)));
        // What a module imports stays as it was said.
        assert_eq!(a[0].static_paths.join(" "), "z a");
        let twice = [("m", "1"), ("a", "1"), ("m", "2")];
        let twice = twice.map(|(path, sha1)| {
            object! {"path"=>path,"sha1"=>sha1,"static"=>array![],"dynamic"=>array![]}
        });
        // The last one of a name is the one that counts.
        let twice = shared.imports(&Value::Array(twice.to_vec())).unwrap();
        let sums: Vec<_> = twice.iter().map(|m| (&*m.path, &*m.sha1)).collect();
        assert_eq!(sums, [("a", "1"), ("m", "1"), ("m", "2")]);
    }

    #[test]
    fn what_no_walk_holds_any_more_goes() {
        let shared = Shared::default();
        let kept = walk(&shared, "kept.test.ts", "0", array![]);
        for n in 0..5 * FEW {
            let file = format!("{n}.test.ts");
            drop(walk(&shared, &file, &n.to_string(), array![]));
        }
        shared.with(|t| {
            assert!(t.names.len() <= FEW + 2, "{}", t.names.len());
            assert!(t.modules.len() <= FEW + 2, "{}", t.modules.len());
            assert!(t.modules["m.ts"].len() <= 2);
        });
        let again = walk(&shared, "kept.test.ts", "0", array![]);
        assert!(Arc::ptr_eq(&kept.paths[1], &again.paths[1]));
    }

    #[test]
    fn an_answer_with_a_part_missing_is_refused() {
        let shared = Shared::default();
        let whole = || object! {"path"=>"m","sha1"=>"1","static"=>array![],"dynamic"=>array![]};
        assert!(shared.imports(&array![whole()]).is_ok());
        for field in ["path", "sha1", "static", "dynamic"] {
            let mut item = whole().as_object().unwrap().clone();
            item.insert(field, 7);
            assert!(
                shared.imports(&array![Value::Object(item)]).is_err(),
                "{field}"
            );
        }
    }
}
