//! v3 property order is observable. Build each list once, then page the
//! ranked parts independently, leaving the full per-file facts intact.
use crate::{
    Options,
    args::Spec,
    cuts::{simulate, split},
    facts::{self, File},
    model::*,
    rank::rank,
    share,
};
use squeal_json::{JsString, Object, Value, object};
use squeal_policy::Kind;
use std::collections::BTreeSet;

fn named(m: &Model, w: &Window, opts: &Options, files: &[File], paths: &[String]) -> Vec<Value> {
    let under = |dir: &str, p: &JsString| {
        if dir.is_empty() || p == dir {
            return true;
        }
        let mut units = p.units();
        dir.encode_utf16().all(|u| Some(u) == units.next()) && units.next() == Some(b'/' as u16)
    };
    let mut matched: Vec<_> = files
        .iter()
        .filter(|f| {
            let path = m.paths.name(f.path);
            paths
                .iter()
                .any(|dir| path == dir.as_str() || (under(dir, path) && m.paths.exists(f.path)))
        })
        .collect();
    matched.sort_by(|a, b| m.paths.cmp(a.path, b.path));
    let mut list = vec![];
    for f in &matched {
        let p = f.path;
        let mut tests: Vec<_> = m.by_path[&p]
            .iter()
            .map(|&i| &m.tests[i])
            .filter(|t| t.automatic())
            .collect();
        tests.sort_by(|a, b| {
            b.seconds()
                .total_cmp(&a.seconds())
                .then_with(|| m.paths.cmp(a.path, b.path))
        });
        let (page, more) = opts.page(&tests);
        let shown = page.iter().map(|t| {
            object! {
                "project" => &t.project, "path" => m.paths.name(t.path), "seconds" => t.duration,
                "mechanisms" => mechanisms(t.bits(p)).collect::<Vec<_>>(), "coverage" => t.state(p).name()
            }
        }).collect::<Vec<_>>();
        let mut json = f.json.clone();
        json.insert("cuts", rank(m, w, Some(p), &[]));
        json.insert("tests", shown);
        json.insert("moreTests", more);
        list.push(json.into());
    }
    for dir in paths {
        if matched.iter().any(|f| under(dir, m.paths.name(f.path))) {
            continue;
        }
        let edits = m.paths.lookup(&dir.into()).map_or(0, |p| w.count(p));
        list.push(object! {
            "path" => dir, "testFiles" => 0, "seconds" => 0, "share" => 0, "edits" => edits as i64,
            "editSeconds" => 0, "editShare" => 0, "mechanisms" => object! {}, "exclusive" => object! {},
            "coverage" => split([0.; 6]), "cuts" => Value::Array(vec![]),
            "tests" => Value::Array(vec![]), "moreTests" => 0
        });
    }
    list
}

fn proposals(m: &Model, history: bool, missing: i64, total: f64, command: &str) -> Vec<Value> {
    let warmup = format!("{command} warmup");
    if m.tests.is_empty() {
        return vec![
            object! {"kind"=>"start","command"=>format!("{command} start"),"runsMissing"=>m.runs_missing},
        ];
    }
    if !history {
        return vec![
            object! {"kind"=>"warmup","command"=>warmup,"testFiles"=>m.tests.len() as i64},
        ];
    }
    let mut list = vec![];
    if missing > 0 {
        list.push(object! {"kind"=>"seconds","command"=>&warmup,"testFiles"=>missing});
    }
    let mut keys = vec![];
    if !m.policy.coverage.enabled {
        keys.push(r#""coverage": { "enabled": true }"#);
    }
    if !m.policy.complexity.enabled {
        keys.push(r#""complexity": { "enabled": true }"#);
    }
    if !keys.is_empty() {
        list.push(object!{"kind"=>"coverage","keys"=>keys,"command"=>warmup,"stale"=>!m.stale.coverage.is_empty()});
        return list;
    }
    let none: Vec<_> = m
        .tests
        .iter()
        .filter(|t| {
            t.automatic()
                && t.duration.is_some()
                && t.runner.records_coverage()
                && !t.coverage.fresh
        })
        .collect();
    if !none.is_empty() {
        let paths = |current| {
            let mut ids: Vec<_> = none
                .iter()
                .filter(|t| t.current == current)
                .map(|t| t.path)
                .collect();
            ids.sort_by(|&a, &b| m.paths.cmp(a, b));
            ids.dedup();
            ids.into_iter().map(|p| m.paths.name(p)).collect::<Vec<_>>()
        };
        let cost = none.iter().map(|t| t.seconds()).sum();
        list.push(object! {
            "kind" => "records", "command" => format!("{command} run --all --force"),
            "retry" => format!("{command} retry"), "testFiles" => none.len() as i64,
            "share" => share(cost, total), "current" => paths(true), "noResult" => paths(false)
        });
    }
    list
}

fn not_recorded(m: &Model) -> i64 {
    m.tests
        .iter()
        .filter(|t| t.automatic() && (t.runner == Kind::Vitest || t.graph.is_some()))
        .map(|t| {
            t.routes
                .iter()
                .filter(|&(&p, &bits)| {
                    bits & (UNWALKED | ENV_FILE) != 0
                        && bits & (IMPORT | SETUP) == 0
                        && m.paths.exists(p)
                })
                .count() as i64
        })
        .sum()
}

fn page<T>(o: &mut Object, opts: &Options, name: &str, list: &[T], json: impl Fn(&T) -> Value) {
    let (page, more) = opts.page(list);
    o.insert(name, Value::Array(page.iter().map(json).collect()));
    let title = format!("{}{}", name[..1].to_uppercase(), &name[1..]);
    o.insert(format!("total{title}"), list.len() as i64);
    o.insert(format!("more{title}"), more);
}

pub fn build(m: &Model, opts: &Options, paths: &[String], spec: &Spec, command: &str) -> Value {
    let w = Window::new(m, &m.edits);
    let suite: Vec<_> = m.tests.iter().filter(|t| t.automatic()).collect();
    let total = suite.iter().map(|t| t.seconds()).sum::<f64>();
    let missing = suite.iter().filter(|t| t.duration.is_none()).count() as i64;
    let history = m.tests.iter().any(|t| {
        t.duration.is_some()
            && (t.automatic() || suite.is_empty() || spec.promotes(&m.groups[t.group].0))
    });
    let on = m.policy.coverage.enabled && m.policy.complexity.enabled;
    let source = match (
        m.tests.iter().any(|t| t.coverage.fresh),
        !m.stale.coverage.is_empty(),
    ) {
        (true, true) => "mixed",
        (true, false) => "current",
        (false, true) => "stale",
        (false, false) => "none",
    };
    let mut o = Object::new();
    o.insert("v", 3);
    o.insert("history", history);
    o.insert(
        "suite",
        object! {
            "testFiles" => suite.len() as i64, "seconds" => total, "withoutSeconds" => missing,
            "withoutClosure" => suite.iter().filter(|t| t.closure.is_none()).count() as i64,
            "leftOut" => (m.tests.len() - suite.len()) as i64
        },
    );
    o.insert("coverageSource", source);
    let times = m.edits.iter().map(|e| e.at);
    let window = times.clone().min().map(|from| {
        object! {
            "from" => from, "to" => times.max(), "edits" => m.edits.len() as i64,
            "rerunSeconds" => w.totals[0], "editMomentSeconds" => w.totals[1]
        }
    });
    o.insert("window", window);
    o.insert("stale", m.stale.json());
    o.insert("coverage", if on { "on" } else { "off" });
    let unmeasured = suite
        .iter()
        .filter(|t| on && !t.runner.records_coverage())
        .map(|t| t.runner.name())
        .collect::<BTreeSet<_>>();
    o.insert("unmeasured", unmeasured.into_iter().collect::<Vec<_>>());
    o.insert("edges", m.edges);
    o.insert(
        "notRecorded",
        if history && m.edges {
            not_recorded(m)
        } else {
            0
        },
    );
    let files = if history {
        facts::files(m, &w, total)
    } else {
        vec![]
    };
    let present: Vec<_> = files.iter().filter(|f| m.paths.exists(f.path)).collect();
    o.insert("absent", (files.len() - present.len()) as i64);
    o.insert("offset", opts.offset as i64);
    o.insert(
        "groups",
        if history {
            facts::groups(m, &w)
        } else {
            vec![]
        },
    );
    o.insert(
        "buckets",
        if history {
            facts::buckets(m, &w)
        } else {
            vec![]
        },
    );
    let cuts = if history && spec.empty() && paths.is_empty() {
        let top = present
            .iter()
            .filter(|f| f.seconds > 0.)
            .take(50)
            .map(|f| f.path)
            .collect::<Vec<_>>();
        rank(m, &w, None, &top)
    } else {
        vec![]
    };
    page(&mut o, opts, "cuts", &cuts, Value::clone);
    let mut by_edits: Vec<_> = present.iter().copied().filter(|f| f.cost > 0.).collect();
    by_edits.sort_by(|a, b| b.cost.total_cmp(&a.cost));
    page(&mut o, opts, "byEdits", &by_edits, |f| {
        f.json.clone().into()
    });
    page(&mut o, opts, "files", &present, |f| f.json.clone().into());
    let tests = if history { facts::tests(m, &w) } else { vec![] };
    page(&mut o, opts, "testFiles", &tests, Value::clone);
    if history && !paths.is_empty() {
        o.insert("named", named(m, &w, opts, &files, paths));
    }
    if history && !spec.empty() {
        o.insert("simulation", simulate(m, &w, spec, true).json(m, spec));
    }
    o.insert("proposals", proposals(m, history, missing, total, command));
    o.into()
}
