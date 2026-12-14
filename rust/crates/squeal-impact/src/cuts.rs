//! Counterfactual reruns: skip cut edges in both walks and remove declared
//! rules together. Any remaining route (including a self edit) keeps the run.
use crate::{args::Spec, called::STATES, model::*, walks::Walk};
use squeal_json::{Object, Value, object};
use std::collections::{HashMap, HashSet};

pub fn split(values: [f64; 6]) -> Value {
    let mut fields = Object::new();
    for (state, n) in STATES.into_iter().zip(values) {
        fields.insert(state, n);
    }
    fields.into()
}
struct Cut<'a> {
    from: HashSet<Id>,
    edges: HashSet<(Id, Option<Id>)>,
    spec: &'a Spec,
}
impl<'a> Cut<'a> {
    fn new(m: &Model, spec: &'a Spec) -> Self {
        let mut edges = HashSet::new();
        let mut from = HashSet::new();
        for (a, b) in &spec.cuts {
            let Some(p) = m.paths.lookup(a) else { continue };
            let target = match b {
                None => None,
                Some(b) => {
                    let Some(q) = m.paths.lookup(b) else { continue };
                    Some(q)
                }
            };
            from.insert(p);
            edges.insert((p, target));
        }
        Self { from, edges, spec }
    }
    fn search(&self, walk: &Walk) -> Option<HashMap<Id, Id>> {
        self.from.iter().any(|&p| walk.reaches(p)).then(|| {
            walk.search(|a, b| {
                self.edges.contains(&(a, None)) || self.edges.contains(&(a, Some(b)))
            })
        })
    }
    fn dropped(&self, m: &Model, w: &Window, i: usize) -> HashSet<Id> {
        let t = &m.tests[i];
        let imports = t.graph.as_ref().and_then(|g| self.search(&g.imports));
        let setup = t.graph.as_ref().and_then(|g| self.search(&g.env.walk));
        if imports.is_none() && setup.is_none() && self.spec.without.is_empty() {
            return HashSet::new();
        }
        w.edited[i]
            .iter()
            .copied()
            .filter(|&p| {
                let bits = t.bits(p);
                bits & !(IMPORT | SETUP | DECLARED) == 0
                    && (bits & IMPORT == 0 || imports.as_ref().is_some_and(|s| !s.contains_key(&p)))
                    && (bits & SETUP == 0 || setup.as_ref().is_some_and(|s| !s.contains_key(&p)))
                    && (bits & DECLARED == 0 || !m.rules.applies(i, p, &self.spec.without))
            })
            .collect()
    }
}

#[derive(Default)]
pub struct Simulation {
    before: [f64; 2],
    after: [f64; 2],
    pub coverage: [[f64; 6]; 2],
    pub tests: i64,
    files: HashMap<Id, (f64, HashSet<usize>)>,
}
fn add(totals: &mut [f64; 2], at: &str, n: f64) {
    if at != "manual" {
        totals[0] += n;
    }
    if at == "edit" {
        totals[1] += n;
    }
}
impl Simulation {
    pub fn saved(&self) -> f64 {
        self.before[0] - self.after[0]
    }
    pub fn json(self, m: &Model, spec: &Spec) -> Value {
        let totals =
            |[window, edit]: [f64; 2]| object! {"windowSeconds"=>window,"editMomentSeconds"=>edit};
        let saved = totals([self.saved(), self.before[1] - self.after[1]]);
        let mut files: Vec<_> = self
            .files
            .into_iter()
            .map(|(p, (sum, set))| (p, sum, set.len()))
            .collect();
        files.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| m.paths.cmp(a.0, b.0)));
        let top = files.into_iter().take(10).map(|(p, sum, n)| {
            object! {"path" => m.paths.name(p), "savedEditSeconds" => sum, "testFiles" => n as i64}
        }).collect::<Vec<_>>();
        let by_coverage = object! {
            "windowSeconds" => split(self.coverage[0]), "editMomentSeconds" => split(self.coverage[1])
        };
        object! {
            "spec" => spec.json(), "before" => totals(self.before), "after" => totals(self.after),
            "saved" => saved, "byCoverage" => by_coverage, "testFiles" => self.tests, "topFiles" => top
        }
    }
}

pub fn simulate(m: &Model, w: &Window, spec: &Spec, detail: bool) -> Simulation {
    let cut = Cut::new(m, spec);
    let mut sim = Simulation {
        before: w.totals,
        after: w.totals,
        ..Default::default()
    };
    for (i, t) in m.tests.iter().enumerate() {
        if w.tests[i].is_empty() {
            continue;
        }
        let at = spec
            .groups
            .iter()
            .rev()
            .find(|(name, _)| *name == m.groups[t.group].0)
            .map_or(&t.at, |(_, at)| at);
        let gone = cut.dropped(m, w, i);
        if gone.is_empty() && *at == t.at {
            continue;
        }
        let mut saved = false;
        for &e in &w.tests[i] {
            let paths = &w.kept[e].paths;
            let triggers = |p: &Id| *p == t.path || t.routes.contains_key(p);
            let lost = !gone.is_empty() && !paths.iter().any(|p| triggers(p) && !gone.contains(p));
            add(&mut sim.after, &t.at, -t.seconds());
            if !lost {
                add(&mut sim.after, at, t.seconds());
            }
            let window = t.automatic() && (lost || at == "manual");
            let edit = t.at == "edit" && (lost || at != "edit");
            if !window && !edit {
                continue;
            }
            saved = true;
            let pairs = paths.iter().copied().filter(triggers);
            let state = pairs
                .clone()
                .map(|p| t.state(p) as usize)
                .min()
                .unwrap_or(5);
            if edit {
                sim.coverage[1][state] += t.seconds();
            }
            if window {
                sim.coverage[0][state] += t.seconds();
                if detail {
                    for p in pairs {
                        let (total, set) = sim.files.entry(p).or_default();
                        *total += t.seconds();
                        set.insert(i);
                    }
                }
            }
        }
        sim.tests += i64::from(saved);
    }
    sim
}
