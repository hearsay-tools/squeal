//! PROBE BRANCH ONLY (032-1313): one whole plan over the file lists of a published bundle.
//! K1313_IN the lists (tools/prep.py), K1313_ROOT the checkout they are of, K1313_N rounds.
use super::*;
use squeal_json::Value;
use squeal_keys::{
    environment::RunnerEnvironment,
    packages::{PackageImport, RunnerPackages},
};
use squeal_watch::{Batch, Watch};
use squeal_wire::runner::FileImports;
use squeal_worktree::WorktreeEnv;
use std::{collections::HashMap, time::Duration};

pub fn cpu() -> f64 {
    let s = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap();
    s.split(' ').next().unwrap().parse::<f64>().unwrap() / 1e6
}
fn rss() -> u64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    let l = s.lines().find(|l| l.starts_with("RssAnon")).unwrap();
    l.split_whitespace().nth(1).unwrap().parse::<u64>().unwrap() / 1024
}
fn strs(v: &Value) -> Vec<&str> {
    v.as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect()
}

#[test]
#[ignore = "probe"]
fn whole_plans() {
    let var = |n: &str| std::env::var(n).unwrap();
    let root = std::path::PathBuf::from(var("K1313_ROOT")).canonicalize().unwrap();
    let rounds: usize = var("K1313_N").parse().unwrap();
    let input = squeal_json::parse(&std::fs::read_to_string(var("K1313_IN")).unwrap()).unwrap();
    let tmp = std::env::temp_dir().canonicalize().unwrap();
    let env = Arc::new(
        WorktreeEnv::new(root.clone(), tmp.clone(), tmp, "/usr/bin/git".into(), None, Default::default()).unwrap(),
    );
    let mut ledger = Ledger::default();
    let mut listing = Listing::new(&env, Duration::from_secs(60)).unwrap();
    let mut watch = Watch::start(&root, listing.watch_spec(&ledger).unwrap(), 0).unwrap();
    let mut names = HashMap::<String, Arc<str>>::new();
    let mut name = |s: &str| names.entry(s.into()).or_insert_with(|| s.into()).clone();
    let mut modules = HashMap::<String, Arc<FileImports>>::new();
    let rows = input["rows"].as_object().unwrap();
    for (p, row) in rows.iter() {
        let p = p.to_string_lossy();
        let row = FileImports {
            path: name(&p),
            sha1: row[0].as_str().unwrap().into(),
            static_paths: strs(&row[1]).into_iter().map(&mut name).collect(),
            dynamic: strs(&row[2]).into_iter().map(&mut name).collect(),
        };
        modules.insert(p.to_string(), Arc::new(row));
    }
    let mut keying = Keying::default();
    let mut closures = vec![];
    let mut learned = vec![];
    for f in input["files"].as_array().unwrap() {
        let (mut bare, mut built) = (BTreeSet::new(), BTreeSet::new());
        for p in strs(&f["graph"]) {
            let row = rows.get(p).unwrap();
            let dir = p.rsplit_once('/').map_or("", |d| d.0);
            bare.extend(strs(&row[3]).into_iter().map(|n| (dir, n)));
            built.extend(strs(&row[4]));
        }
        let import = |(from, name): (&str, &str)| PackageImport {
            from: from.into(),
            name: name.into(),
            manifest: false,
        };
        closures.push(Closure {
            test_file: TestFileRef::new(f["project"].as_str().unwrap(), f["path"].as_str().unwrap()),
            paths: strs(&f["walk"]).into_iter().map(&mut name).collect(),
            imports: Some(strs(&f["graph"]).into_iter().map(|p| modules[p].clone()).collect()),
            globs: None,
            own_walk: false,
            packages: Some(RunnerPackages {
                imports: bare.into_iter().map(import).collect(),
                builtins: built.into_iter().map(Into::into).collect(),
                runner: vec![],
            }),
        });
        learned.push(f["report"].clone());
    }
    let report = squeal_json::object! {"observed" => Value::Array(learned)};
    keying.learn(&mut ledger, &report).unwrap();
    drop(report);
    let (mut producers, mut environments) = (vec![], vec![]);
    for e in input["environments"].as_array().unwrap() {
        let project = e["project"].as_str().unwrap();
        let identity = Identity::container("v26.15.1", "linux", "x64").unwrap();
        producers.push((project.to_owned(), Producer { identity, env: env.clone() }));
        environments.push(Environment {
            runner: RunnerEnvironment {
                project: project.into(),
                runner_name: "vitest".into(),
                runner_version: "5.0.3".into(),
                adapter_version: "4+observe.10".into(),
                resolved_config: e["config"].as_str().unwrap().into(),
                files: strs(&e["files"]).into_iter().map(Into::into).collect(),
            },
            root: None,
            observed_loads: false,
            filters_from: None,
            optional_files: vec![".env".into(), ".env.test".into()],
            elsewhere: None,
            walks: None,
            packages: Some(RunnerPackages::default()),
            imports: None,
            roots: Some(vec!["test".into()]),
        });
    }
    drop(input);
    let policy = squeal_policy::load_policy(&root).policy;
    let edited = var("K1313_EDIT");
    let edit = root.join(&edited);
    let text = std::fs::read_to_string(&edit).unwrap();
    let mut held = None;
    let mut spent = vec![];
    for round in 0..=rounds {
        if round > 0 {
            let now = format!("{text}// {round}\n");
            std::fs::write(&edit, &now).unwrap();
            let old = modules[&edited].clone();
            let new = Arc::new(FileImports {
                path: old.path.clone(),
                sha1: squeal_keys::digest::sha1_hex(&[now.as_bytes()]),
                static_paths: old.static_paths.clone(),
                dynamic: old.dynamic.clone(),
            });
            for c in &mut closures {
                for m in c.imports.iter_mut().flatten().filter(|m| Arc::ptr_eq(m, &old)) {
                    *m = new.clone();
                }
            }
            modules.insert(edited.clone(), new);
        }
        for turn in 0.. {
            assert!(turn < 9);
            let batch = Batch { paths: vec![], lost: None, reconcile: true };
            let pass = listing.stage(&mut ledger, &mut watch, &batch, 1000, 1000).unwrap();
            listing.accept(&mut ledger, pass).unwrap();
            let read = Observation { policy: &policy, producers: &producers, environments: &environments, closures: &closures };
            let at = cpu();
            let index = keying.refresh_for(&mut ledger, &mut listing, &read, &mut [], true).unwrap();
            let took = cpu() - at;
            println!("round {round} turn {turn}: {took:.0} ms whole={} rss {} MB", index.is_some(), rss());
            if let Some(index) = index {
                if round > 1 { spent.push(took); }
                let mut all: Vec<_> = index.rows().iter().map(|(_, k)| (&k.key, &k.view, k.inputs.len(), k.closure.len())).collect();
                all.sort();
                let sum = squeal_keys::digest::sha1_hex(&[format!("{all:?}").as_bytes()]);
                println!("  keys {} {sum} places {}", all.len(), all.iter().map(|a| a.3).sum::<usize>());
                held = Some(index);
                break;
            }
        }
    }
    std::fs::write(&edit, &text).unwrap();
    drop(held);
    spent.sort_by(f64::total_cmp);
    println!("RESULT median {:.0} ms of {spent:.0?} rss {}", spent[spent.len() / 2], rss());
}
