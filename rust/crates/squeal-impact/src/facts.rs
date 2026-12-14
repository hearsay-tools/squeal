//! Reach, route and group facts. A multi-file edit counts once per test in
//! the window. A source receives only the cost of its own automatic reach.
use crate::{called::State, cuts::split, model::*, number, share};
use squeal_json::{JsString, Object, Value, object};
use squeal_keys::js::compare_utf16;
use std::collections::{HashMap, HashSet};

pub fn groups(m: &Model, w: &Window) -> Vec<Value> {
    m.groups
        .iter()
        .enumerate()
        .map(|(index, (name, at))| {
            let (mut count, mut seconds, mut cost) = (0, 0., 0.);
            for (i, t) in m.tests.iter().enumerate() {
                if t.group != index {
                    continue;
                }
                count += 1;
                seconds += t.seconds();
                cost += t.seconds() * w.tests[i].len() as f64;
            }
            object! {
                "name" => name, "at" => at, "inSuite" => at != "manual",
                "testFiles" => count, "seconds" => seconds,
                "editSeconds" => cost, "editShare" => share(cost, w.totals[0])
            }
        })
        .collect()
}

fn readers(m: &Model, w: &Window) -> HashMap<Id, JsString> {
    let mut folders = HashMap::<&str, HashSet<Id>>::new();
    for (i, t) in m.tests.iter().enumerate() {
        if !t.automatic() || w.tests[i].is_empty() || t.outside < 10 {
            continue;
        }
        let folder = m
            .paths
            .name(t.path)
            .as_str()
            .expect("test paths come from SQLite TEXT")
            .rsplit_once('/')
            .map_or(".", |(dir, _)| dir);
        folders.entry(folder).or_default().insert(t.path);
    }
    let mut result = HashMap::new();
    for (dir, tests) in folders {
        for &p in &tests {
            result.insert(
                p,
                if tests.len() > 1 {
                    format!("{dir}/*").into()
                } else {
                    m.paths.name(p).clone()
                },
            );
        }
    }
    result
}

#[derive(Default)]
struct Bucket<'a> {
    all: f64,
    alone: f64,
    observers: Vec<(&'static str, &'a JsString, f64, HashSet<usize>)>,
    index: HashMap<(&'static str, &'a JsString), usize>,
}
impl<'a> Bucket<'a> {
    fn observe(&mut self, mode: &'static str, name: &'a JsString, i: usize, seconds: f64) {
        let index = *self.index.entry((mode, name)).or_insert_with(|| {
            self.observers.push((mode, name, 0., HashSet::new()));
            self.observers.len() - 1
        });
        let entry = &mut self.observers[index];
        entry.2 += seconds;
        entry.3.insert(i);
    }
    fn json(mut self, name: &str, observed: bool, window: f64) -> Value {
        let mut b = Object::new();
        b.insert("mechanism", name);
        b.insert("editSeconds", self.all);
        b.insert("editShare", share(self.all, window));
        b.insert("exclusiveEditSeconds", self.alone);
        b.insert("exclusiveEditShare", share(self.alone, window));
        if observed {
            self.observers
                .sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.1.cmp(b.1)));
            let list = self
                .observers
                .into_iter()
                .take(10)
                .map(|(mode, group, seconds, tests)| {
                    object! {
                        "mode" => mode, "group" => group, "testFiles" => tests.len() as i64,
                        "editSeconds" => seconds, "editShare" => share(seconds, window)
                    }
                })
                .collect::<Vec<_>>();
            b.insert("observers", list);
        }
        b.into()
    }
}

pub fn buckets(m: &Model, w: &Window) -> Vec<Value> {
    let readers = readers(m, w);
    let mut buckets: [Bucket; 5] = Default::default();
    for (i, t) in m.tests.iter().enumerate() {
        if !t.automatic() {
            continue;
        }
        for &e in &w.tests[i] {
            let paths = &w.kept[e].paths;
            let union = paths.iter().fold(0, |bits, &p| bits | t.bits(p));
            let alone = mechanisms(union).count() == 1 && !paths.contains(&t.path);
            for (bucket, (_, mask)) in buckets.iter_mut().zip(MECHANISMS) {
                if mask & union == 0 {
                    continue;
                }
                bucket.all += t.seconds();
                if alone {
                    bucket.alone += t.seconds();
                }
                if mask & (RUNTIME | CHILD) == 0 {
                    continue;
                }
                if let Some(reader) = readers.get(&t.path) {
                    bucket.observe("broad test reader", reader, i, t.seconds());
                } else {
                    for &p in paths {
                        if t.bits(p) & mask != 0 {
                            bucket.observe("observed path", m.paths.name(p), i, t.seconds());
                        }
                    }
                }
            }
        }
    }
    buckets
        .into_iter()
        .zip(MECHANISMS)
        .map(|(bucket, (name, mask))| bucket.json(name, mask & (CHILD | RUNTIME) != 0, w.totals[0]))
        .collect()
}

pub struct File {
    pub path: Id,
    pub seconds: f64,
    pub cost: f64,
    pub json: Object,
}
fn add(o: &mut Object, key: &str, n: f64) {
    o.insert(key, o.get(key).map_or(0., number) + n);
}

pub fn files(m: &Model, w: &Window, suite: f64) -> Vec<File> {
    let mut files = vec![];
    for (&path, indexes) in &m.by_path {
        let (mut all, mut exclusive) = (Object::new(), Object::new());
        let mut coverage = [0.; 6];
        let (mut count, mut seconds) = (0, 0.);
        for &i in indexes {
            let t = &m.tests[i];
            if !t.automatic() {
                continue;
            }
            count += 1;
            seconds += t.seconds();
            let bits = t.bits(path);
            for name in mechanisms(bits) {
                add(&mut all, name, t.seconds());
            }
            if mechanisms(bits).count() == 1
                && let Some(name) = mechanisms(bits).next()
            {
                add(&mut exclusive, name, t.seconds());
            }
            coverage[t.state(path) as usize] += t.seconds();
        }
        if count == 0 {
            continue;
        }
        let edits = w.count(path);
        let cost = seconds * edits as f64;
        let mut json = Object::new();
        json.insert("path", m.paths.name(path));
        json.insert("testFiles", count);
        json.insert("seconds", seconds);
        json.insert("mechanisms", all);
        json.insert("exclusive", exclusive);
        json.insert("coverage", split(coverage));
        json.insert("share", share(seconds, suite));
        json.insert("edits", edits as i64);
        json.insert("editSeconds", cost);
        json.insert("editShare", share(cost, w.totals[0]));
        files.push(File {
            path,
            seconds,
            cost,
            json,
        });
    }
    files.sort_by(|a, b| {
        b.seconds
            .total_cmp(&a.seconds)
            .then_with(|| m.paths.cmp(a.path, b.path))
    });
    files
}

pub fn tests(m: &Model, w: &Window) -> Vec<Value> {
    let mut list = vec![];
    for (i, t) in m.tests.iter().enumerate() {
        if !t.automatic() {
            continue;
        }
        let edits = w.tests[i].len();
        let called = t.coverage.record.then(|| {
            t.sources
                .iter()
                .filter(|&&p| t.state(p) == State::Called)
                .count()
        });
        let uncalled = t.sources.len() - called.unwrap_or_default();
        let json = object! {
            "project" => &t.project, "path" => m.paths.name(t.path), "seconds" => t.duration,
            "sources" => t.sources.len() as i64, "called" => called.map(|n| n as i64),
            "edits" => edits as i64, "outside" => t.outside as i64, "coverageFresh" => t.coverage.fresh
        };
        list.push((
            t.seconds() * edits as f64,
            t.seconds() * uncalled as f64,
            t,
            json,
        ));
    }
    list.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| b.1.total_cmp(&a.1))
            .then_with(|| m.paths.cmp(a.2.path, b.2.path))
            .then_with(|| compare_utf16(&a.2.project, &b.2.project))
    });
    list.into_iter().map(|t| t.3).collect()
}
