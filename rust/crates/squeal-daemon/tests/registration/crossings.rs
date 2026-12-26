//! 032-649 to 651 beside 032-602 and 032-734: results of another worktree
//! that were saved without a listing, and those that come with a checkout.
use super::fixture::{journal::drive, *};
use crate::common::git;
use squeal_daemon::registration::{Handle, Owners};
use squeal_engine::outcomes::{Known, Outcome};
use squeal_scheduler::capacity::Capacity;
use squeal_store::layout::worktree_id_of_real_path;
use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Runner {
    Node,
    Vitest,
}
use Runner::*;

mod pruned;

fn source(n: usize) -> String {
    format!("s{n:02}.mjs")
}
fn test(n: usize) -> String {
    format!("t{n:02}.test.mjs")
}
/// The test of this source fails for a value below zero.
fn write(root: &Path, n: usize, value: i64) {
    fs::write(root.join(source(n)), format!("export default {value};")).unwrap();
}

fn modules(root: &Path, runner: Runner) {
    fs::create_dir(root.join("node_modules")).unwrap();
    if runner == Vitest {
        let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
        let own = own.canonicalize().unwrap();
        symlink(own, root.join("node_modules/vitest")).unwrap();
    }
}

fn id(root: &Path) -> String {
    worktree_id_of_real_path(root.to_str().unwrap())
}

/// A clone with `files` sources, each with a test file, and a second worktree.
fn clone(runner: Runner, files: usize) -> (Repo, PathBuf) {
    let repo = Repo::init(|root| {
        let (kind, import) = match runner {
            Node => {
                let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
                let app = r#""name":"app","include":["*.test.mjs"]"#;
                let kind = format!(r#""nodeTest":[{{"node":"{node}",{app}}}],"#);
                (kind, "import test from 'node:test'")
            }
            Vitest => (String::new(), "import {test} from 'vitest'"),
        };
        let config = format!(
            r#"{{{kind}"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}},"lint":{{"enabled":false}}}}"#
        );
        fs::write(root.join("squeal.config.json"), config).unwrap();
        fs::write(root.join("package.json"), r#"{"type":"module"}"#).unwrap();
        fs::write(root.join(".gitignore"), "node_modules\n").unwrap();
        if runner == Vitest {
            let config = "export default {test:{cache:false,include:['*.test.mjs']}};";
            fs::write(root.join("vitest.config.mjs"), config).unwrap();
        }
        modules(root, runner);
        for n in 0..files {
            write(root, n, 1);
            let from = source(n);
            let text = format!(
                "{import};import n from './{from}';test('works',()=>{{if(n<0)throw Error('red')}});"
            );
            fs::write(root.join(test(n)), text).unwrap();
        }
    });
    let peer = repo.root.parent().unwrap().join("peer");
    git(
        &repo.root,
        &["worktree", "add", "-q", "--detach", "../peer"],
    );
    modules(&peer, runner);
    (repo, peer)
}

fn pool(repo: &Repo) -> Owners {
    Owners::new(
        repo.scratch.clone(),
        repo.writer.clone(),
        Capacity::new(4.try_into().unwrap(), 2.try_into().unwrap()),
        temp(repo),
        Duration::from_secs(30),
    )
    .unwrap()
}

/// How often each test file ran in this worktree.
fn runs(repo: &Repo, root: &Path) -> BTreeMap<String, i64> {
    let sql = "SELECT value->>'path' p,count(*) FROM runs,json_each(test_files)
        WHERE worktree_id=? GROUP BY p";
    repo.read(|tx| {
        tx.prepare(sql)?
            .query_map([id(root)], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    })
}

fn news(repo: &Repo, root: &Path) -> Vec<(String, String)> {
    let sql = "SELECT c.test_path,t.kind FROM transitions t JOIN checks c ON c.id=t.check_id
        WHERE t.worktree_id=? AND c.kind='test' ORDER BY t.id";
    repo.read(|tx| {
        tx.prepare(sql)?
            .query_map([id(root)], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    })
}

/// All results, once each is of the present state. Which tests are red then?
fn settled(h: &Handle, red: &[usize]) -> BTreeMap<String, Known> {
    let mut all = BTreeMap::new();
    wait(|| {
        let files = h.refresh(true, end()).unwrap().detail.unwrap().files;
        all.clear();
        for f in files {
            let known = f.known.filter(|k| k.key.as_ref() == Some(&f.key));
            let (true, Some(mut known)) = (f.current && !f.looks_again, known) else {
                return false;
            };
            // A report and the rows can differ in their order.
            known.states.sort_by_key(|s| format!("{:?}", s.check));
            all.insert(f.file.path, known);
        }
        !all.is_empty()
    });
    let failed = |k: &Known| k.states.iter().any(|s| s.outcome == Outcome::Fail);
    let failing: Vec<_> = all.iter().filter(|(_, k)| failed(k)).collect();
    let failing: Vec<_> = failing.into_iter().map(|(name, _)| name.clone()).collect();
    let red: Vec<_> = red.iter().map(|&n| test(n)).collect();
    assert_eq!(failing, red);
    all
}

fn retire(h: Handle) {
    assert!(!h.retire(end()).unwrap().failed);
}

/// 602 saves these results without a listing after the run. The other worktree
/// makes the same keys by itself, so they are right there, and what the runs
/// read is an input there too.
#[test]
#[ignore = "requires paired Node executables"]
fn a_result_saved_without_a_listing_is_right_in_the_other_worktree() {
    const FILES: usize = 5;
    for runner in [Node, Vitest] {
        let (repo, peer) = clone(runner, FILES);
        for root in [&repo.root, &peer] {
            write(root, 3, -1);
        }
        let mut first = repo.at(&repo.root, "first");
        drive(&mut first, |j| j.engine().control().ready);
        let steps = first.engine().key_steps();
        drive(&mut first, |j| {
            let files = j.engine().status().files;
            files.len() == FILES && files.iter().all(|f| f.current)
        });
        assert_eq!(first.engine().key_steps(), steps, "{runner:?}: a listing");
        let ran = runs(&repo, &repo.root);
        assert_eq!(ran.len(), FILES);

        let pool = pool(&repo);
        let second = pool.start(settings(&peer)).unwrap();
        let all = settled(&second, &[3]);
        for (name, known) in &all {
            let from = if *name == test(3) { &peer } else { &repo.root };
            assert_eq!(known.run.worktree, id(from), "{runner:?} {name}");
        }
        let failure = BTreeMap::from([(test(3), 1)]);
        assert_eq!(runs(&repo, &peer), failure, "{runner:?}");
        // Each edit reaches the test that was taken over, and no other.
        write(&peer, 1, -1);
        settled(&second, &[1, 3]);
        write(&peer, 3, 1);
        settled(&second, &[1]);
        // The new failure of the first ran once more.
        let ran = BTreeMap::from([(test(1), 2), (test(3), 2)]);
        assert_eq!(runs(&repo, &peer), ran, "{runner:?}");
        drop(first);
        retire(second);
    }
}

const MOVED: usize = 30;
const RED: usize = 7;

/// A checkout of `MOVED` sources is catch-up (734). `ahead`: the first
/// worktree has gone on to another state since it ran that one.
fn checkout(runner: Runner, ahead: bool) {
    let (repo, peer) = clone(runner, MOVED + 2);
    let root = &repo.root;
    git(root, &["branch", "old"]);
    let pool = pool(&repo);
    // Of its own, for the first state.
    let second = pool.start(settings(&peer)).unwrap();
    let old = settled(&second, &[]);
    let own = runs(&repo, &peer);
    assert_eq!(own.values().sum::<i64>(), MOVED as i64 + 2);

    let first = pool.start(settings(root)).unwrap();
    settled(&first, &[]);
    assert!(runs(&repo, root).is_empty());
    for n in 0..MOVED {
        write(root, n, if n == RED { -1 } else { 2 });
    }
    let next = settled(&first, &[RED]);
    git(root, &["commit", "-qam", "next"]);
    git(root, &["branch", "next"]);
    if ahead {
        for n in 0..MOVED {
            write(root, n, 3);
        }
        settled(&first, &[]);
    }

    let told = news(&repo, &peer).len();
    git(&peer, &["switch", "-q", "next"]);
    let here = settled(&second, &[RED]);
    let mut ran = own;
    *ran.get_mut(&test(RED)).unwrap() += 1;
    assert_eq!(
        runs(&repo, &peer),
        ran,
        "{runner:?} {ahead}: only the failure"
    );
    for (name, known) in &here {
        assert_eq!(known.key, next[name].key, "{name}");
        if *name == test(RED) {
            assert_eq!(known.run.worktree, id(&peer), "001-170");
        } else {
            assert_eq!(
                known,
                &(if known.run.worktree == id(root) {
                    &next
                } else {
                    &old
                })[name]
            );
        }
    }
    assert_eq!(
        news(&repo, &peer).split_off(told),
        [(test(RED), "pass-to-fail".into())]
    );

    // And back: all of its own, the fix is told once.
    git(&peer, &["switch", "-q", "old"]);
    assert_eq!(settled(&second, &[]).len(), MOVED + 2);
    assert_eq!(runs(&repo, &peer), ran);
    assert_eq!(news(&repo, &peer).len(), told + 2);

    // An edit after a checkout is one: its test runs, and no other.
    git(&peer, &["switch", "-q", "next"]);
    write(&peer, 5, -1);
    settled(&second, &[5, RED]);
    // Its failure is new, so it ran once more.
    *ran.get_mut(&test(5)).unwrap() += 2;
    assert_eq!(runs(&repo, &peer), ran);
    retire(second);
    retire(first);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_checkout_of_a_state_that_another_worktree_passed_runs_only_its_failure() {
    for runner in [Node, Vitest] {
        checkout(runner, false);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_checkout_of_a_state_that_another_worktree_has_left_runs_only_its_failure() {
    for runner in [Node, Vitest] {
        checkout(runner, true);
    }
}

/// Why the files of this worktree have no result (737).
fn reasons(repo: &Repo, root: &Path) -> String {
    let sql = "SELECT coalesce((SELECT value FROM meta WHERE key=?),'[]')";
    let key = format!("unknown-files:{}", id(root));
    repo.read(|tx| tx.query_row(sql, [key], |r| r.get(0)))
}

/// 737: a run that took too long leaves its reason at the key, and the result
/// that the other worktree has for that key answers it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_that_is_taken_over_ends_the_reason_of_a_time_limit() {
    let (repo, peer) = clone(Node, 2);
    let hang = peer.parent().unwrap().join("hang");
    for root in [&repo.root, &peer] {
        let path = root.join("squeal.config.json");
        let config = fs::read_to_string(&path).unwrap();
        let config = config.replacen('{', r#"{"runner":{"timeoutMs":2500},"#, 1);
        fs::write(path, config).unwrap();
        let text = "import test from 'node:test';import fs from 'node:fs';import n from './s00.mjs';
test('works',async()=>{while(n>1&&process.cwd().endsWith('peer')&&fs.existsSync('../hang'))await new Promise(r=>setTimeout(r,20));});";
        fs::write(root.join(test(0)), text).unwrap();
    }
    let pool = pool(&repo);
    let second = pool.start(settings(&peer)).unwrap();
    settled(&second, &[]);
    fs::write(hang, "").unwrap();
    write(&peer, 0, 2);
    wait(|| reasons(&repo, &peer) != "[]");
    write(&peer, 0, 1);
    settled(&second, &[]);

    write(&repo.root, 0, 2);
    let first = pool.start(settings(&repo.root)).unwrap();
    settled(&first, &[]);
    let ran = runs(&repo, &peer);
    write(&peer, 0, 2);
    let all = settled(&second, &[]);
    assert_eq!(all[&test(0)].run.worktree, id(&repo.root));
    assert_eq!(runs(&repo, &peer), ran);
    assert_eq!(reasons(&repo, &peer), "[]");
    retire(first);
    retire(second);
}
