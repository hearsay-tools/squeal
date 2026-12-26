//! 032-655. The worktree gets a state back that it has run itself.
use super::fixture::*;
use crate::common::git;
use squeal_daemon::registration::Handle;
use squeal_engine::outcomes::{Known, Outcome};
use squeal_store::layout::worktree_id_of_real_path;
use std::fs;

const PASS: &str = "import test from 'node:test';test('works',()=>{});test('other',()=>{});";
const FAIL: &str =
    "import test from 'node:test';test('works',()=>{throw Error('red')});test('other',()=>{});";
const HANGS: &str =
    "import test from 'node:test';test('works',()=>new Promise(r=>setTimeout(r,20000)));";
const TEST: &str = "x.test.mjs";

fn runs(repo: &Repo) -> i64 {
    repo.read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0)))
}

/// Without a result that says something the news stay as they are.
fn news(repo: &Repo) -> Vec<String> {
    repo.read(|tx| {
        tx.prepare(
            "SELECT t.kind FROM transitions t JOIN checks c ON c.id=t.check_id
             WHERE c.kind='test' ORDER BY t.id",
        )?
        .query_map([], |r| r.get(0))?
        .collect()
    })
}

/// The present key and its result, once that is another one than `from`.
fn current(h: &Handle, from: Option<&Known>) -> Known {
    let mut known = None;
    wait(|| {
        let mut d = h.refresh(true, end()).unwrap().detail.unwrap();
        let Some(f) = d.files.pop() else { return false };
        known = f.known.filter(|k| {
            f.current
                && !f.looks_again
                && k.key.as_ref() == Some(&f.key)
                && from.is_none_or(|o| o.key != k.key)
        });
        known.is_some()
    });
    known.unwrap()
}

fn sorted(mut k: Known) -> Known {
    k.states.sort_by_key(|s| format!("{:?}", s.check));
    k
}

#[derive(Clone, Copy, Debug)]
enum Way {
    Undo,
    Stash,
    Switch,
    Delete,
}

/// What the first state is known as again, and the news since it was left.
fn there_and_back(old: &str, new: &str, way: Way) -> Vec<String> {
    let repo = Repo::live(old, true);
    let root = &repo.root;
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(root)).unwrap();
    let first = current(&h, None);
    let before = news(&repo).len();
    let test = root.join(TEST);
    let git = |args: &[&str]| git(root, args);
    match way {
        Way::Undo | Way::Stash => fs::write(&test, new).unwrap(),
        Way::Switch => {
            git(&["branch", "old"]);
            fs::write(&test, new).unwrap();
            git(&["commit", "-qam", "new"]);
            git(&["branch", "new"]);
        }
        Way::Delete => fs::remove_file(&test).unwrap(),
    }
    if let Way::Delete = way {
        wait(|| {
            let d = h.refresh(true, end()).unwrap().detail.unwrap();
            d.files.is_empty()
        });
    } else {
        current(&h, Some(&first));
    }
    let ran = runs(&repo);
    match way {
        Way::Undo => fs::write(&test, old).unwrap(),
        Way::Stash => git(&["stash", "push", "-q", "-m", "own-earlier"]),
        Way::Switch => git(&["switch", "-q", "old"]),
        Way::Delete => git(&["checkout", "-q", "--", TEST]),
    }
    let again = current(&h, None);
    assert_eq!(sorted(again.clone()), sorted(first.clone()), "{way:?}");
    // Another listing has nothing to add.
    fs::write(root.join("later.mjs"), "").unwrap();
    assert_eq!(current(&h, None), again);
    match way {
        Way::Stash => git(&["stash", "pop", "-q"]),
        Way::Switch => git(&["switch", "-q", "new"]),
        _ => {}
    }
    if let Way::Stash | Way::Switch = way {
        current(&h, Some(&first));
    }
    assert_eq!(runs(&repo), ran, "{way:?}");
    let wt = worktree_id_of_real_path(root.to_str().unwrap());
    let own: i64 = repo.read(|tx| {
        tx.query_row(
            "SELECT count(*) FROM known_states WHERE worktree_id=? AND origin_kind='own'
             AND origin_worktree IS NULL AND validity='current'",
            [&wt],
            |r| r.get(0),
        )
    });
    assert_eq!(own, 3);
    // The rows prove themselves to the next engine.
    let last = current(&h, None);
    assert!(!h.retire(end()).unwrap().failed);
    let h = pool.start(settings(root)).unwrap();
    assert_eq!(current(&h, None), last);
    assert_eq!(runs(&repo), ran);
    assert!(!h.retire(end()).unwrap().failed);
    news(&repo).split_off(before)
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_own_earlier_pass_stands_again_and_ends_the_failure_once() {
    let none: [&str; 0] = [];
    let edited = format!("{PASS}//");
    assert_eq!(there_and_back(PASS, &edited, Way::Undo), none);
    assert_eq!(there_and_back(PASS, "", Way::Delete), none);
    let once = ["pass-to-fail", "fail-to-pass"];
    assert_eq!(there_and_back(PASS, FAIL, Way::Undo), once);
    let and_again = [&once[..], &["pass-to-fail"]].concat();
    assert_eq!(there_and_back(PASS, FAIL, Way::Stash), and_again);
    assert_eq!(there_and_back(PASS, FAIL, Way::Switch), and_again);
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_own_earlier_failure_is_news_again_without_a_run() {
    let once = ["fail-to-pass", "pass-to-fail"];
    assert_eq!(there_and_back(FAIL, PASS, Way::Undo), once);
    let and_again = [&once[..], &["fail-to-pass"]].concat();
    assert_eq!(there_and_back(FAIL, PASS, Way::Stash), and_again);
    assert_eq!(there_and_back(FAIL, PASS, Way::Switch), and_again);
    assert_eq!(there_and_back(FAIL, "", Way::Delete), ["first-seen-fail"]);
}

/// It never got a verdict, so its state has none when it returns.
#[test]
#[ignore = "requires paired Node executables"]
fn an_unfinished_run_is_no_earlier_result() {
    let repo = Repo::live(PASS, true);
    let path = repo.root.join("squeal.config.json");
    let text = fs::read_to_string(&path).unwrap();
    let limit = r#"{"runner":{"timeoutMs":1500},"#;
    fs::write(path, text.replacen('{', limit, 1)).unwrap();
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    current(&h, None);
    let mut before = runs(&repo);
    for _ in 0..2 {
        fs::write(repo.root.join(TEST), HANGS).unwrap();
        wait(|| {
            let mut d = h.refresh(true, end()).unwrap().detail.unwrap();
            let k = d.files.remove(0).known.unwrap();
            k.states.iter().any(|s| s.outcome == Outcome::Unknown)
        });
        assert!(runs(&repo) > before);
        fs::write(repo.root.join(TEST), PASS).unwrap();
        current(&h, None);
        before = runs(&repo);
    }
    assert!(!h.retire(end()).unwrap().failed);
}

/// What a clean-up leaves of a set, or another writer puts in its place, does
/// not have what the run recorded of it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_set_that_is_not_as_its_run_stored_it_is_no_earlier_result() {
    const RUN: &str = "WHERE id=(SELECT run_id FROM results WHERE key=?1 LIMIT 1)";
    let row = |n: usize| {
        format!(
            "DELETE FROM results WHERE rowid=(SELECT rowid FROM results WHERE key=?1
             ORDER BY rowid LIMIT 1 OFFSET {n})"
        )
    };
    let no_record =
        format!(r#"UPDATE runs SET test_files=replace(test_files,'"sets"','"x"') {RUN}"#);
    let later = format!(
        r#"INSERT INTO runs SELECT 'later',worktree_id,revision,replace(test_files,'"sets"','"x"'),
        checkpoint_id,log_dir,started_at,ended_at,end_state FROM runs {RUN}"#
    );
    let of_later = "UPDATE results SET run_id='later' WHERE key=?1".into();
    let passed = "UPDATE results SET outcome='pass' WHERE key=?1".into();
    let all = "DELETE FROM results WHERE key=?1".into();
    let moved = "UPDATE results SET key=?1 WHERE key<>?1".into();
    for damage in [
        vec![row(0)],
        vec![row(1)],
        vec![row(2)],
        vec![no_record],
        vec![later, of_later],
        vec![passed],
        vec![all, moved],
    ] {
        let repo = Repo::live(FAIL, true);
        let (pool, _) = single_slot(&repo);
        let h = pool.start(settings(&repo.root)).unwrap();
        let fail = current(&h, None);
        fs::write(repo.root.join(TEST), PASS).unwrap();
        current(&h, Some(&fail));
        let db = repo.fault_db();
        for sql in &damage {
            assert!(db.execute(sql, [&fail.key]).unwrap() > 0, "{sql}");
        }
        fs::write(repo.root.join(TEST), FAIL).unwrap();
        let again = current(&h, None);
        assert_eq!(again.key, fail.key);
        assert_ne!(again.run, fail.run, "{damage:?}");
        assert!(again.states.iter().any(|s| s.outcome == Outcome::Fail));
        assert!(!h.retire(end()).unwrap().failed);
    }
}

/// The rows of a run that is no longer on record: the test runs, and the
/// worktree goes on, also after a restart.
#[test]
#[ignore = "requires paired Node executables"]
fn an_earlier_result_whose_run_is_not_on_record_is_run_again() {
    for restart in [false, true] {
        let repo = Repo::live(PASS, true);
        let (pool, _) = single_slot(&repo);
        let mut h = pool.start(settings(&repo.root)).unwrap();
        let first = current(&h, None);
        fs::write(repo.root.join(TEST), FAIL).unwrap();
        let fail = current(&h, Some(&first));
        let sql = "DELETE FROM runs WHERE id=?";
        assert_eq!(
            repo.fault_db().execute(sql, [&first.run.run_id]).unwrap(),
            1
        );
        if restart {
            assert!(!h.retire(end()).unwrap().failed);
        }
        fs::write(repo.root.join(TEST), PASS).unwrap();
        if restart {
            h = pool.start(settings(&repo.root)).unwrap();
        }
        let again = current(&h, Some(&fail));
        assert_eq!(again.key, first.key);
        assert_ne!(again.run, first.run);
        fs::write(repo.root.join(TEST), FAIL).unwrap();
        assert_eq!(current(&h, Some(&again)).run, fail.run);
        assert!(!h.retire(end()).unwrap().failed);
    }
}

/// The run goes from the store after the look-up and before the write.
#[test]
#[ignore = "requires paired Node executables"]
fn a_run_that_is_dropped_before_the_write_is_no_earlier_result() {
    use journal::{drive, settle};
    use squeal_engine::assembly::Write;
    let repo = Repo::live(PASS, true);
    let mut j = repo.start("one");
    settle(&mut j);
    let first = j.engine().status().files.remove(0).known.unwrap();
    let answer = first.clone();
    j.engine_mut().dormant_results(move |files| {
        let at = |(_, key): &&(_, String)| Some(key) == answer.key.as_ref();
        let hit = files.iter().find(at);
        Ok(hit
            .map(|(f, _)| (f.clone(), answer.clone()))
            .into_iter()
            .collect())
    });
    let write = |text: &str| fs::write(repo.root.join(TEST), text).unwrap();
    write(FAIL);
    j.engine_mut().reconcile();
    settle(&mut j);
    write(PASS);
    j.engine_mut().reconcile();
    drive(&mut j, |j| {
        let held = matches!(j.engine().pending(), Some((_, Write::Inventory(_))));
        held && !j.engine().pending_inherited().is_empty()
    });
    let sql = "DELETE FROM runs WHERE id=?";
    let run = [&first.run.run_id];
    assert_eq!(repo.fault_db().execute(sql, run).unwrap(), 1);
    settle(&mut j);
    let last = j.engine().status().files.remove(0).known.unwrap();
    assert_eq!(last.key, first.key);
    assert_ne!(last.run, first.run);
    j.retire().unwrap();
}

/// The same bytes under another variable have another key.
#[test]
#[ignore = "requires paired Node executables"]
fn a_result_of_another_environment_is_not_an_earlier_one() {
    let repo = Repo::live(PASS, true);
    let path = repo.root.join("squeal.config.json");
    let text = fs::read_to_string(&path).unwrap();
    let allow = r#"{"env":{"allowlist":["FLAVOR"]},"#;
    fs::write(path, text.replacen('{', allow, 1)).unwrap();
    let (pool, _) = single_slot(&repo);
    let mut all = vec![];
    // The third one is the first environment again.
    for flavor in ["a", "b", "a"] {
        let mut s = settings(&repo.root);
        s.env.insert("FLAVOR".into(), flavor.into());
        let h = pool.start(s).unwrap();
        all.push(current(&h, None));
        assert!(!h.retire(end()).unwrap().failed);
    }
    assert_ne!(all[0].key, all[1].key);
    assert_ne!(all[0].run, all[1].run);
    assert_eq!((&all[0].key, &all[0].run), (&all[2].key, &all[2].run));
}

/// The same bytes beside another version of a package have another key.
#[test]
#[ignore = "requires paired Node executables"]
fn a_result_beside_another_install_is_not_an_earlier_one() {
    let repo = Repo::live(&format!("import 'a';{PASS}"), true);
    let modules = repo.root.join("node_modules");
    let (pool, _) = single_slot(&repo);
    let (mut all, mut count) = (vec![], vec![]);
    // The third one is the first install again.
    for version in ["1.0.0", "2.0.0", "1.0.0"] {
        let dir = modules.join("a");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("index.js"), "").unwrap();
        let package = format!(r#"{{"name":"a","version":"{version}"}}"#);
        fs::write(dir.join("package.json"), &package).unwrap();
        let lock = format!(r#"{{"packages":{{"node_modules/a":{package}}}}}"#);
        fs::write(modules.join(".package-lock.json"), lock).unwrap();
        let h = pool.start(settings(&repo.root)).unwrap();
        all.push(current(&h, None));
        count.push(runs(&repo));
        assert!(!h.retire(end()).unwrap().failed);
    }
    assert_ne!(all[0].key, all[1].key);
    assert_ne!(all[0].run, all[1].run);
    assert!(count[1] > count[0]);
    assert_eq!((&all[0].key, &all[0].run), (&all[2].key, &all[2].run));
    assert_eq!(count[1], count[2]);
}

/// Somebody asked for a run. The state that comes back before it can start
/// has a result, and is run.
#[test]
#[ignore = "requires paired Node executables"]
fn a_run_that_was_asked_for_is_not_answered_from_the_store() {
    use journal::{drive, settle};
    use squeal_engine::assembly::Write;
    use squeal_store::repos::TestFileRef;
    for asked in [false, true] {
        let repo = Repo::live(PASS, true);
        let mut j = repo.start("one");
        settle(&mut j);
        let first = j.engine().status().files.remove(0).known.unwrap();
        let answer = first.clone();
        j.engine_mut().dormant_results(move |files| {
            let at = |(_, key): &&(_, String)| Some(key) == answer.key.as_ref();
            Ok((files.iter().find(at))
                .map(|(f, _)| (f.clone(), answer.clone()))
                .into_iter()
                .collect())
        });
        let write = |text: &str| fs::write(repo.root.join(TEST), text).unwrap();
        write(FAIL);
        j.engine_mut().reconcile();
        settle(&mut j);
        assert_eq!(runs(&repo), 2);
        j.engine_mut().hold_until(Some(u64::MAX));
        if asked {
            let files = [TestFileRef::new("app", TEST)];
            j.engine_mut().request_live_forced(&files).unwrap();
        }
        write(PASS);
        j.engine_mut().reconcile();
        drive(&mut j, |j| {
            matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
        });
        assert_eq!(j.engine().pending_inherited().is_empty(), asked);
        j.engine_mut().hold_until(None);
        settle(&mut j);
        assert_eq!(runs(&repo), 2 + i64::from(asked));
        let last = j.engine().status().files.remove(0).known.unwrap();
        assert_eq!(last.key, first.key);
        assert_eq!(last.run == first.run, !asked);
        j.retire().unwrap();
    }
}
