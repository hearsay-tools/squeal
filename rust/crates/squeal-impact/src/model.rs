//! One intern table per snapshot. Only the edit index changes for a named file
//! or the synthetic window used to rank cuts before the first edit.
use crate::{coverage::View, declared::Rules, walks::Graph};
use squeal_json::{Object, Value};
use squeal_policy::{Kind, Policy};
use std::{
    cell::OnceCell,
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    rc::Rc,
};

pub type Id = u32;
#[derive(Default)]
pub struct Paths {
    ids: HashMap<Rc<str>, Id>,
    names: Vec<Rc<str>>,
    root: PathBuf,
    present: Vec<OnceCell<bool>>,
    barrels: Vec<OnceCell<bool>>,
}
impl Paths {
    pub fn id(&mut self, path: &str) -> Id {
        if let Some(id) = self.ids.get(path) {
            return *id;
        }
        let id = self.names.len() as Id;
        let name = Rc::from(path);
        self.ids.insert(Rc::clone(&name), id);
        self.names.push(name);
        self.present.push(OnceCell::new());
        self.barrels.push(OnceCell::new());
        id
    }
    pub fn lookup(&self, path: &str) -> Option<Id> {
        self.ids.get(path).copied()
    }
    pub fn list(&mut self, v: &Value) -> Vec<Id> {
        crate::items(v)
            .iter()
            .filter_map(Value::as_str)
            .map(|p| self.id(p))
            .collect()
    }
    pub fn name(&self, id: Id) -> &str {
        &self.names[id as usize]
    }
    pub fn cmp(&self, a: Id, b: Id) -> std::cmp::Ordering {
        squeal_keys::js::compare_utf16(self.name(a), self.name(b))
    }
    pub fn exists(&self, id: Id) -> bool {
        *self.present[id as usize].get_or_init(|| self.root.join(self.name(id)).exists())
    }
    pub fn barrel(&self, id: Id) -> bool {
        *self.barrels[id as usize].get_or_init(|| {
            let name = self.name(id);
            std::fs::read_to_string(self.root.join(name))
                .is_ok_and(|s| squeal_graph::barrel::is_barrel(&s, name))
        })
    }
}

pub const IMPORT: u8 = 1;
pub const UNWALKED: u8 = 2;
pub const SETUP: u8 = 4;
pub const ENV_FILE: u8 = 8;
pub const DECLARED: u8 = 16;
pub const RUNTIME: u8 = 32;
pub const CHILD: u8 = 64;
pub const MECHANISMS: [(&str, u8); 5] = [
    ("setup", SETUP | ENV_FILE),
    ("declared", DECLARED),
    ("import", IMPORT | UNWALKED),
    ("childProcess", CHILD),
    ("runtimeRead", RUNTIME),
];
pub fn mechanisms(bits: u8) -> impl Iterator<Item = &'static str> {
    MECHANISMS
        .into_iter()
        .filter_map(move |(m, b)| (b & bits != 0).then_some(m))
}

pub struct Test {
    pub project: String,
    pub path: Id,
    pub runner: Kind,
    pub group: usize,
    pub at: String,
    pub duration: Option<f64>,
    pub current: bool,
    pub closure: Option<Vec<Id>>,
    pub observed: HashMap<Id, u8>,
    pub graph: Option<Graph>,
    pub coverage: View,
    pub routes: HashMap<Id, u8>,
    pub sources: Vec<Id>,
    pub outside: usize,
}
impl Test {
    pub fn seconds(&self) -> f64 {
        self.duration.unwrap_or_default()
    }
    pub fn automatic(&self) -> bool {
        self.at != "manual"
    }
    pub fn bits(&self, p: Id) -> u8 {
        self.routes.get(&p).copied().unwrap_or_default()
    }
    fn route(&self, p: Id, module: bool, declared: bool) -> u8 {
        let mut bits = self.observed.get(&p).copied().unwrap_or_default();
        if let Some(graph) = &self.graph {
            if graph.imports.reaches(p) {
                bits |= IMPORT;
            }
            if graph.env.files.contains(&p) {
                bits |= if graph.env.walk.reaches(p) {
                    SETUP
                } else {
                    ENV_FILE
                };
            }
        }
        if declared {
            bits |= DECLARED;
            if module && self.graph.is_none() {
                bits |= UNWALKED;
            }
        }
        if bits == 0 {
            if module { UNWALKED } else { RUNTIME }
        } else {
            bits
        }
    }
}

#[derive(Clone)]
pub struct Edit {
    pub at: i64,
    pub paths: Vec<Id>,
}
#[derive(Default)]
pub struct Stale {
    pub closures: Vec<i64>,
    pub walks: Vec<i64>,
    pub coverage: Vec<i64>,
}
impl Stale {
    pub fn json(&self) -> Value {
        let times = self
            .closures
            .iter()
            .chain(&self.walks)
            .chain(&self.coverage);
        let Some(oldest) = times.clone().min() else {
            return Value::Null;
        };
        let mut out = Object::new();
        out.insert("closures", self.closures.len() as i64);
        out.insert("walks", self.walks.len() as i64);
        out.insert("oldestAt", *oldest);
        out.insert("newestAt", times.max().copied());
        if !self.coverage.is_empty() {
            out.insert(
                "coverage",
                squeal_json::object! {
                    "testFiles" => self.coverage.len() as i64,
                    "oldestAt" => self.coverage.iter().min().copied(),
                    "newestAt" => self.coverage.iter().max().copied()
                },
            );
        }
        out.into()
    }
}
pub struct Model {
    pub paths: Paths,
    pub tests: Vec<Test>,
    pub groups: Vec<(String, String)>,
    pub rules: Rules,
    pub policy: Policy,
    pub runs_missing: bool,
    pub edges: bool,
    pub stale: Stale,
    pub by_path: HashMap<Id, Vec<usize>>,
    pub own: HashMap<Id, Vec<usize>>,
    pub edits: Vec<Edit>,
}
impl Model {
    pub fn prepare(&mut self, root: &Path) {
        self.paths.root = root.to_owned();
        for (i, t) in self.tests.iter_mut().enumerate() {
            self.own.entry(t.path).or_default().push(i);
            let Some(paths) = t.closure.as_ref() else {
                continue;
            };
            let env = t.graph.iter().flat_map(|g| g.env.ordered.iter());
            for &p in paths.iter().chain(env) {
                let name = self.paths.name(p);
                if p == t.path || name.ends_with('/') || t.routes.contains_key(&p) {
                    continue;
                }
                let module = matches!(
                    name.rsplit_once('.'),
                    Some((
                        _,
                        "js" | "ts" | "jsx" | "tsx" | "mts" | "cts" | "mjs" | "cjs" | "py"
                    ))
                );
                let bits = t.route(p, module, self.rules.applies(i, p, &[]));
                if module && bits & !(CHILD | RUNTIME) == 0 {
                    t.outside += 1;
                }
                t.routes.insert(p, bits);
                t.sources.push(p);
                self.by_path.entry(p).or_default().push(i);
            }
        }
        self.edits.retain_mut(|edit| {
            let mut seen = HashSet::new();
            edit.paths
                .retain(|p| seen.insert(*p) && self.paths.exists(*p));
            !edit.paths.is_empty()
        });
    }
}

pub struct Window<'a> {
    pub kept: &'a [Edit],
    pub edits: HashMap<Id, Vec<usize>>,
    pub tests: Vec<Vec<usize>>,
    pub edited: Vec<Vec<Id>>,
    pub totals: [f64; 2],
}
impl<'a> Window<'a> {
    pub fn new(m: &Model, kept: &'a [Edit]) -> Self {
        let mut tests = vec![vec![]; m.tests.len()];
        let mut edits = HashMap::<Id, Vec<usize>>::new();
        for (e, edit) in kept.iter().enumerate() {
            for &p in &edit.paths {
                edits.entry(p).or_default().push(e);
                for &i in m.by_path.get(&p).into_iter().chain(m.own.get(&p)).flatten() {
                    if tests[i].last() != Some(&e) {
                        tests[i].push(e);
                    }
                }
            }
        }
        let mut totals = [0.; 2];
        let mut edited = vec![];
        for (i, t) in m.tests.iter().enumerate() {
            let cost = t.seconds() * tests[i].len() as f64;
            if t.automatic() {
                totals[0] += cost;
            }
            if t.at == "edit" {
                totals[1] += cost;
            }
            edited.push(
                t.sources
                    .iter()
                    .copied()
                    .filter(|p| edits.contains_key(p))
                    .collect(),
            );
        }
        Self {
            kept,
            edits,
            tests,
            edited,
            totals,
        }
    }
    pub fn count(&self, p: Id) -> usize {
        self.edits.get(&p).map_or(0, Vec::len)
    }
}
