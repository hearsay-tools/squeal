//! Shortest paths nominate candidates only. Score each candidate with the
//! same all-routes simulation as explicit flags, not the nomination weight.
use crate::{
    args::Spec,
    cuts::{simulate, split},
    model::*,
    share,
    walks::Walk,
};
use squeal_json::{Object, Value};
use squeal_keys::js::compare_utf16;
use std::collections::HashMap;

#[derive(Default)]
struct Weights {
    edges: HashMap<(Id, Id), f64>,
    nodes: HashMap<Id, f64>,
}
impl Weights {
    fn credit(&mut self, m: &Model, walk: &Walk, mut child: Id, w: f64) {
        while let Some(&parent) = walk.parents.get(&child)
            && parent != child
        {
            *self.edges.entry((parent, child)).or_default() += w;
            if !m.own.contains_key(&parent) {
                *self.nodes.entry(parent).or_default() += w;
            }
            child = parent;
        }
    }
}

fn weights(m: &Model, w: &Window) -> Weights {
    let mut weights = Weights::default();
    for (i, test) in m.tests.iter().enumerate() {
        let Some(g) = &test.graph else { continue };
        if !test.automatic() {
            continue;
        }
        for &p in &w.edited[i] {
            let seconds = test.seconds() * w.count(p) as f64;
            if test.bits(p) & IMPORT != 0 {
                weights.credit(m, &g.imports, p, seconds);
            }
            if test.bits(p) & SETUP != 0 {
                weights.credit(m, &g.env.walk, p, seconds);
            }
        }
    }
    weights
}

type Firing<'a> = (&'a str, f64, Vec<Option<&'a str>>);
fn inputs<'a>(m: &'a Model, w: &Window) -> Vec<Firing<'a>> {
    let mut fired = HashMap::new();
    for rule in &m.rules.list {
        let mut seconds = 0.;
        for &p in &rule.paths {
            let count = w.count(p);
            if count == 0 {
                continue;
            }
            for &i in m.by_path.get(&p).into_iter().flatten() {
                if rule.indexes.contains(&i) {
                    seconds += m.tests[i].seconds() * count as f64;
                }
            }
        }
        if seconds == 0. {
            continue;
        }
        let (sum, tests) = fired.entry(rule.input.as_str()).or_insert((0., vec![]));
        *sum += seconds;
        let name = rule.tests.as_deref();
        if !tests.contains(&name) {
            tests.push(name);
        }
    }
    let mut list: Vec<_> = fired.into_iter().map(|(k, (s, t))| (k, s, t)).collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| compare_utf16(a.0, b.0)));
    list
}

#[derive(PartialOrd, Ord, PartialEq, Eq, Clone, Copy)]
enum Kind {
    Edge,
    Node,
    Input,
}
struct Candidate<'a> {
    kind: Kind,
    from: &'a str,
    to: Option<&'a str>,
    tests: Vec<Option<&'a str>>,
}
fn candidates<'a>(m: &'a Model, w: &Window, named: bool) -> Vec<Candidate<'a>> {
    let [e, n, d] = if named { [5, 5, 3] } else { [20, 10, 10] };
    let weights = weights(m, w);
    let mut edges: Vec<_> = weights.edges.into_iter().collect();
    edges.sort_by(|(a, x), (b, y)| {
        y.total_cmp(x)
            .then_with(|| m.paths.cmp(a.0, b.0))
            .then_with(|| m.paths.cmp(a.1, b.1))
    });
    let mut nodes: Vec<_> = weights.nodes.into_iter().collect();
    nodes.sort_by(|(a, x), (b, y)| y.total_cmp(x).then_with(|| m.paths.cmp(*a, *b)));
    let mut list = vec![];
    for ((a, b), _) in edges.into_iter().take(e) {
        list.push(Candidate {
            kind: Kind::Edge,
            from: m.paths.name(a),
            to: Some(m.paths.name(b)),
            tests: vec![],
        });
    }
    for (a, _) in nodes.into_iter().take(n) {
        list.push(Candidate {
            kind: Kind::Node,
            from: m.paths.name(a),
            to: None,
            tests: vec![],
        });
    }
    for (from, _, tests) in inputs(m, w).into_iter().take(d) {
        list.push(Candidate {
            kind: Kind::Input,
            from,
            to: None,
            tests,
        });
    }
    list
}

/// Global ranking uses the top fifty present files without history. Named
/// ranking always uses just that file's own edits (one synthetic if quiet).
pub fn rank(m: &Model, w: &Window, named: Option<Id>, top: &[Id]) -> Vec<Value> {
    let edits;
    let scoring;
    let pseudo = named.map_or(w.kept.is_empty(), |p| w.count(p) == 0);
    let window = w.totals[0];
    let one = |p| Edit {
        at: 0,
        paths: vec![p],
    };
    let w = if pseudo || named.is_some() {
        edits = match named {
            Some(p) if pseudo => vec![one(p)],
            Some(p) => w.edits[&p].iter().map(|&i| w.kept[i].clone()).collect(),
            None => top.iter().copied().take(50).map(one).collect(),
        };
        scoring = Window::new(m, &edits);
        &scoring
    } else {
        w
    };
    if w.kept.is_empty() {
        return vec![];
    }
    let mut ranked = vec![];
    for c in candidates(m, w, named.is_some()) {
        let mut spec = Spec::default();
        if c.kind == Kind::Input {
            spec.without.push(c.from.into());
        } else {
            spec.cuts.push((c.from.into(), c.to.map(str::to_string)));
        }
        let result = simulate(m, w, &spec, false);
        let saved = result.saved();
        if saved <= 0. {
            continue;
        }
        let per = saved / w.kept.len() as f64;
        let mut obj = Object::new();
        obj.insert(
            "kind",
            match c.kind {
                Kind::Edge => "import-edge",
                Kind::Node => "import-node",
                Kind::Input => "declared-input",
            },
        );
        obj.insert("from", c.from);
        obj.insert("to", c.to);
        if c.kind == Kind::Node {
            obj.insert(
                "barrel",
                m.paths.lookup(c.from).is_some_and(|p| m.paths.barrel(p)),
            );
        }
        if c.kind == Kind::Input {
            obj.insert("tests", c.tests);
        }
        obj.insert("savedEditSeconds", if pseudo { 0. } else { saved });
        obj.insert(
            "savedEditShare",
            if pseudo { 0. } else { share(saved, window) },
        );
        obj.insert("savedPerEditSeconds", per);
        obj.insert("testFiles", result.tests);
        obj.insert("byCoverage", split(result.coverage[0]));
        ranked.push((
            per,
            c.kind,
            c.from,
            c.to.unwrap_or_default(),
            Value::from(obj),
        ));
    }
    ranked.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then(a.1.cmp(&b.1))
            .then_with(|| compare_utf16(a.2, b.2))
            .then_with(|| compare_utf16(a.3, b.3))
    });
    if named.is_some() {
        ranked.truncate(3);
    }
    ranked.into_iter().map(|r| r.4).collect()
}
