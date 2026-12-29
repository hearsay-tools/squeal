//! Independent probe. Included only in the review workflow.
use super::*;
use crate::keying::{FileKey, Packed};
use squeal_json::{array, object, Value};
use squeal_wire::runner::FileImports;
use std::{path::Path, fs::{File, FileTimes}, sync::atomic::Ordering};

fn next(r: &mut u64) -> usize {
    *r ^= *r << 13; *r ^= *r >> 7; *r ^= *r << 17; *r as usize
}
fn closure(project: &str, path: &str, target: &str, root: &Path) -> Closure {
    Closure {
        test_file: TestFileRef::new(project, path), paths: vec![target.into()],
        imports: Some(vec![Arc::new(FileImports {
            path: path.into(), sha1: squeal_keys::digest::sha1_hex(&[&fs::read(root.join(path)).unwrap()]),
            static_paths: vec![target.into()], dynamic: vec![],
        })]), globs: None, own_walk: true, packages: None,
    }
}
pub(super) fn refresh(keys: &mut Keying, listing: &mut Listing, ledger: &mut Ledger, watch: &mut Watch,
    read: &Observation<'_>, whole: bool) -> io::Result<Index> {
    for _ in 0..12 {
        let pass = listing.stage(ledger, watch, &Batch { paths: vec![], lost: None, reconcile: true }, 100, 1000)?;
        listing.accept(ledger, pass)?;
        if let Some(index) = keys.refresh_for(ledger, listing, read, &mut [], whole)? { return Ok(index); }
    }
    panic!("registration did not settle")
}
fn pack(key: &FileKey, ledger: &Ledger) -> io::Result<Vec<u8>> {
    // Same uncompressed graph encoding as inventory/capture.rs; do not rely on Pack::eq.
    let mut positions = std::collections::HashMap::new();
    let mut rows = vec![];
    for entry in key.imports.as_deref().unwrap_or_default() {
        let path = |id| crate::keying::path(ledger, id).map(str::to_owned);
        let names = |ids: &[crate::paths::PathId]| ids.iter().map(|&id| path(id)).collect::<io::Result<Vec<_>>>();
        let at = *positions.entry(entry.path).or_insert(rows.len());
        let row = array![path(entry.path)?, Value::from(names(&entry.static_paths)?), Value::from(names(&entry.dynamic)?)];
        if at == rows.len() { rows.push(row); } else { rows[at] = row; }
    }
    let bytes = squeal_json::to_string(&Value::Array(rows)).into_bytes();
    let hash = squeal_keys::walk::walk_hash(&bytes);
    let held = key.pack.get(|| Ok(Packed { hash: hash.clone(), bytes: bytes.clone() }))?;
    assert_eq!(held.hash, hash, "stale pack hash");
    assert_eq!(held.bytes, bytes, "stale pack payload");
    Ok(held.bytes.clone())
}
fn canonical(key: &FileKey, ledger: &Ledger) -> io::Result<String> {
    let path = |id| crate::keying::path(ledger, id).map(str::to_owned);
    let names = |ids: &[crate::paths::PathId]| -> io::Result<Vec<String>> {
        let mut v = ids.iter().map(|&id| path(id)).collect::<io::Result<Vec<_>>>()?; v.sort(); Ok(v)
    };
    let dir = |id: Option<crate::paths::PathId>| id.map(path).transpose();
    let mut listings = key.listings.iter().map(|(id,h)| Ok((dir(*id)?,h.clone()))).collect::<io::Result<Vec<_>>>()?; listings.sort();
    let mut trees = key.trees.iter().map(|&id| dir(id)).collect::<io::Result<Vec<_>>>()?; trees.sort();
    Ok(format!("{:?}", (
        (&key.key,&key.dependencies,&key.runtime,&key.view,&key.outside,&key.loose,&key.top,&key.bare,key.globs,key.git),
        key.closure_paths(ledger)?,
        (names(&key.inputs)?,names(&key.unmade)?,names(&key.declared)?,names(&key.created)?,names(&key.excluded)?),
        (listings,trees), pack(key,ledger)?
    )))
}
#[test]
fn review_random_equality() -> io::Result<()> {
    fixture("review-random", |root, listing, ledger, watch, initial| {
        let total = std::env::var("REVIEW_SERIES").ok().and_then(|v| v.parse().ok()).unwrap_or(2000);
        let mut r = 1117u64;
        let (mut steps, mut reused, mut parts, mut part_whole) = (0, 0, 0, 0);
        let mut counts = [0usize; 24];
        for series in 0..total {
            let mut keys = Keying::default();
            let mut reports = vec![];
            let mut paths = vec!["t".to_owned(), "u".to_owned(), "v".to_owned()];
            for name in ["t", "u", "v", "a", "b", "data", "cfg", "runtime"] { fs::write(root.join(name), "one")?; }
            for name in ["package.json", "package-lock.json"] { fs::write(root.join(name), "{}")?; }
            fs::write(root.join(".gitignore"), "")?;
            let mut policy = initial.policy.clone();
            policy.insert("inputs", object! {"t*" => array!["a"], "u*" => array!["b"]});
            let mut env = initial.environments[0].clone();
            env.runner.files = vec!["cfg".into(), "package.json".into(), "package-lock.json".into()];
            let mut project = "app".to_owned();
            let mut target = "a".to_owned();
            let mut previous_part = false;
            let mut actions = (0..24).collect::<Vec<_>>();
            for i in (1..actions.len()).rev() { let j = next(&mut r) % (i + 1); actions.swap(i, j); }
            // Every series starts by actually warming all files.
            for step in 0..=actions.len() {
                let action = if step == 0 { 24 } else { actions[step-1] };
                if action < 24 { counts[action] += 1; }
                match action {
                    0 => fs::write(root.join("a"), format!("a-{series}-{step}"))?,
                    1 => { let text = fs::read(root.join("b"))?; fs::write(root.join("b"), text)?; },
                    2 => { if root.join("data").exists() { fs::remove_file(root.join("data"))?; } },
                    3 => fs::write(root.join("data"), "created")?,
                    4 => { let old = paths[1].clone(); let new = if old == "u" { "renamed" } else { "u" }; fs::rename(root.join(old), root.join(new))?; paths[1] = new.into(); },
                    5 => target = if target == "a" { "b" } else { "a" }.into(),
                    6 => fs::write(root.join("package-lock.json"), format!("{{\"lockfileVersion\":3,\"name\":\"s{series}\"}}"))?,
                    7 => fs::write(root.join("package.json"), format!("{{\"name\":\"s{series}\"}}"))?,
                    8 => { env.runner.resolved_config = format!("{{\"sequence\":{series}}}"); fs::write(root.join("cfg"), format!("config{series}"))?; },
                    9 => policy.insert("inputs", object! {"u*" => array!["a"], "t*" => array!["b"]}),
                    10 => { policy.insert("globalInputs", array!["data"]); env.runner.files.push("data".into()); },
                    11 => policy.insert("runtimeFiles", array![object! {"project" => project.clone(), "tests" => array!["v*"], "paths" => array!["runtime"], "createdByRun" => false}]),
                    12 => policy.insert("groups", object! {"review" => object! {"include" => array!["t*"]}}),
                    13 => { project = "renamed-project".into(); env.runner.project = project.clone(); policy.insert("runtimeFiles", array![]); },
                    14 => { env.runner.runner_version = "4".into(); },
                    15 | 16 => {
                        let report = object! {"observed" => array![object! {"testFile" => object! {"project" => project.clone(), "path" => paths[0].clone()}, "paths" => array!["data"], "directories" => array![]}]};
                        if action == 15 { keys.learn(ledger, &report)?; }
                        else { keys.merge_shared(ledger, |_| true, |_, _| false, Some(&report), &[])?; }
                        reports.push(report);
                    },
                    17 => fs::write(root.join(".gitignore"), "data\n")?,
                    18 => fs::write(root.join(".gitignore"), "")?,
                    19 => {
                        let at = root.join("v"); let mtime = fs::metadata(&at)?.modified()?;
                        fs::write(&at, "two")?; File::options().write(true).open(at)?.set_times(FileTimes::new().set_modified(mtime))?;
                    },
                    20 => fs::write(root.join("v"), "one")?,
                    21 => policy.insert("inputs", array![]),
                    22 => policy.insert("inputs", object! {"t*" => array!["a", "data"], "u*" => array!["b"]}),
                    23 => {
                        if let Some(map) = policy.get("inputs").and_then(Value::as_object) {
                            let mut rows = map.iter().map(|(k,v)|(k.clone(),v.clone())).collect::<Vec<_>>(); rows.reverse();
                            policy.insert("inputs", squeal_json::Object::from_iter(rows));
                        }
                    },
                    _ => {},
                }
                let closures = paths.iter().map(|p| closure(&project, p, &target, root)).collect::<Vec<_>>();
                let whole = step == 0 || next(&mut r) % 3 == 0;
                if previous_part && whole { part_whole += 1; }
                if !whole { parts += 1; }
                previous_part = !whole;
                let size = 1 + next(&mut r) % closures.len();
                let producers = [(project.clone(), initial.producers[0].1.clone())];
                let read = Observation { policy: &policy, producers: &producers, environments: std::slice::from_ref(&env), closures: if whole { &closures } else { &closures[..size] } };
                let before = super::super::REVIEW_HITS.load(Ordering::Relaxed);
                let warm = refresh(&mut keys, listing, ledger, watch, &read, whole).map_err(|e| io::Error::other(format!("series {series} step {step} action {action}: {e}")))?;
                reused += super::super::REVIEW_HITS.load(Ordering::Relaxed) - before;
                let mut cold = Keying::default();
                let mut cold_ledger = Ledger::default();
                let mut cold_listing = Listing::new(&initial.producers[0].1.env, Duration::from_secs(5))?;
                let mut cold_watch = Watch::start(root, cold_listing.watch_spec(&cold_ledger)?, 0)?;
                for report in &reports { cold.learn(&mut cold_ledger, report)?; }
                let fresh = refresh(&mut cold, &mut cold_listing, &mut cold_ledger, &mut cold_watch, &read, whole)?;
                assert_eq!(warm.rows().len(), fresh.rows().len());
                for c in read.closures {
                    let a = warm.get(ledger, &c.test_file).unwrap();
                    let b = fresh.get(&cold_ledger, &c.test_file).unwrap();
                    assert_eq!(canonical(a, ledger)?, canonical(b, &cold_ledger)?, "series={series} step={step} action={action} whole={whole}");
                    assert_eq!(pack(a, ledger)?, pack(b, &cold_ledger)?);
                }
                steps += 1;
            }
        }
        eprintln!("ROW equality series={total} listings={steps} actual_memo_hits={reused} parts={parts} part_before_whole={part_whole} mismatches=0 actions={counts:?}");
        assert!(reused > 100 && part_whole > 100);
        Ok(())
    })
}

fn rss() -> String { fs::read_to_string("/proc/self/status").unwrap().lines().find(|s| s.starts_with("VmRSS:")).unwrap().to_owned() }
#[test]
fn review_memory_and_work() -> io::Result<()> {
    fixture("review-memory", |root, listing, ledger, watch, initial| {
        let mut keys = Keying::default();
        let mut closures = vec![];
        for n in 0..2600 { let name = format!("test{n}"); fs::write(root.join(&name), "test")?; closures.push(closure("app", &name, "t", root)); }
        let mut policy = initial.policy.clone();
        policy.insert("inputs", object! {"test*" => array!["t"]});
        fn read<'a>(initial: &Observation<'a>, policy: &'a squeal_json::Object, closures: &'a [Closure]) -> Observation<'a> { Observation { policy, closures, ..*initial } }
        eprintln!("ROW memory phase=before {}", rss());
        let index = refresh(&mut keys, listing, ledger, watch, &read(&initial, &policy, &closures), true)?;
        for (_, k) in index.rows() { pack(k, ledger)?; }
        drop(index);
        eprintln!("ROW memory phase=2600 {} memo={:?} rules={:?}", rss(), keys.memo.review_stats(), keys.selection.review_stats());
        for n in 0..50 {
            policy.insert("inputs", object! {"test*" => array!["t"], format!("unused{n}*") => array!["t"]});
            drop(refresh(&mut keys, listing, ledger, watch, &read(&initial, &policy, &closures), true)?);
            if n % 10 == 9 { eprintln!("ROW memory policy_changes={} {} memo={:?} rules={:?}", n+1, rss(), keys.memo.review_stats(), keys.selection.review_stats()); }
        }
        for size in [1, 60] {
            super::super::VIEWS.set(0);
            let before = super::super::REVIEW_HITS.load(Ordering::Relaxed);
            drop(refresh(&mut keys, listing, ledger, watch, &read(&initial, &policy, &closures[..size]), false)?);
            eprintln!("ROW work size={size} edit=false views={} hits={}", super::super::VIEWS.get(), super::super::REVIEW_HITS.load(Ordering::Relaxed)-before);
            fs::write(root.join("t"), format!("edit{size}"))?;
            super::super::VIEWS.set(0);
            drop(refresh(&mut keys, listing, ledger, watch, &read(&initial, &policy, &closures[..size]), false)?);
            eprintln!("ROW work size={size} edit=true views={}", super::super::VIEWS.get());
            drop(refresh(&mut keys, listing, ledger, watch, &read(&initial, &policy, &closures), true)?);
        }
        Ok(())
    })
}
