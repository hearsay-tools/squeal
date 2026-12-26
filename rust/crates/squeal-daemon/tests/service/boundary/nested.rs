//! 032-767: what is behind a linked folder is seen by nobody but the test. A
//! test that imports from there keeps no result, and the news of every other
//! test must not wait for it. A nested repository hides nothing (032-880).
use super::settling::tree::*;
use super::told::all;
use super::*;
use std::{os::unix::fs::symlink, path::Path};

const B: &str = "b.test.mjs";
const ENTRY_B: &str = "  [app] b.test.mjs";

fn session(t: &Tree, name: &str) -> Tree {
    Tree {
        root: t.root.clone(),
        home: t.home.clone(),
        id: t.id.clone(),
        session: name.into(),
    }
}
#[track_caller]
fn once(f: &Fixture, sessions: &[&Tree], change: &str) {
    for t in sessions {
        let text = told(t.batch(f), change, ENTRY_B);
        assert_eq!(text.matches(ENTRY_B).count(), 1, "{text}");
        t.silent(f);
    }
}

const A: &str = "a.test.mjs";
const D: &str = "d.test.mjs";
const WHY: &str =
    "no result of it is saved: it imports parts/x.mjs, a file behind the linked folder parts";

/// `d` imports `parts/x.mjs`, and `parts` is a link if `linked`.
fn begun(linked: bool) -> (Fixture, Tree) {
    let reads = r#""graph":{"parts/x.mjs":["d.test.mjs"]}"#;
    begun_with(reads, "parts", |parts| {
        if linked {
            link(parts);
        }
    })
}
/// The folder moves, and a link to it takes its place.
fn link(folder: &Path) {
    fs::rename(folder, folder.with_file_name("real")).unwrap();
    symlink("real", folder).unwrap();
}
fn unlink(folder: &Path) {
    fs::remove_file(folder).unwrap();
    fs::rename(folder.with_file_name("real"), folder).unwrap();
}
fn begun_with(reads: &str, folder: &str, then: impl Fn(&Path)) -> (Fixture, Tree) {
    let peer = json(&format!(
        r#"{{"files":["a.test.mjs","b.test.mjs","c.test.mjs","d.test.mjs"],{reads}}}"#
    ));
    start_with(peer, &["app"], |s| {
        let sub = s.root.join(folder);
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("x.mjs"), "export default 1;").unwrap();
        then(&sub);
    })
}
fn keyed(f: &Fixture, t: &Tree) -> bool {
    let fresh = t.handle(f).fresh(end()).unwrap();
    fresh.files.iter().find(|f| f.path == D).unwrap().keyed
}
fn phase(f: &Fixture, t: &Tree) -> Value {
    let v = t.status(f);
    let rows = v["files"].as_array().unwrap();
    rows.iter().find(|r| r["path"] == D).unwrap()["phase"].clone()
}
/// Its row in the store: whether it has a key, what it waits for, and why
/// `squeal status` says that it has no result.
fn stored(f: &Fixture, t: &Tree) -> (bool, Option<String>, Option<String>) {
    let id = squeal_store::layout::worktree_id_of_real_path(t.root.to_str().unwrap());
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        let sql = "SELECT key IS NOT NULL,pending,(SELECT e.value->>'reason'
            FROM meta m, json_each(m.value) e WHERE m.key='unknown-files:'||worktree_id
            AND e.value->>'key' IS NULL AND e.value->'testFile'->>'path'=k.path)
            FROM test_file_keys k WHERE worktree_id=? AND path=?";
        tx.query_row(sql, [id.as_str(), D], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
    })
    .unwrap()
}
fn never() -> (bool, Option<String>, Option<String>) {
    (false, None, Some(WHY.into()))
}
/// `b` fails and passes again, and each session hears both.
#[track_caller]
fn news(f: &Fixture, sessions: &[&Tree], text: &str) {
    all(f, sessions[0], &[B], true, &format!("broken {text}"));
    once(f, sessions, FAILED);
    all(f, sessions[0], &[B], false, &format!("repaired {text}"));
    once(f, sessions, FIXED);
}
fn again(f: &Fixture, t: &mut Tree) {
    f.service.unregister(&t.root, &t.id, end()).unwrap();
    t.id = f.register();
    wait(|| t.status(f)["observation"]["ready"].as_bool() == Some(true));
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_and_its_fix_are_told_beside_a_linked_folder() {
    let (f, t) = begun(true);
    // Its key is one that no hook may use, in the engine and in the store.
    assert!(!keyed(&f, &t));
    assert_eq!(stored(&f, &t), never());
    all(&f, &t, &[B], false, "listed");
    t.silent(&f);
    all(&f, &t, &[B], true, "broken");
    once(&f, &[&t], FAILED);
    let new = session(&t, "new");
    new.introduce(&f);
    all(&f, &t, &[B], false, "repaired");
    once(&f, &[&t, &new], FIXED);
    all(&f, &t, &[B], true, "broken again");
    once(&f, &[&t, &new], FAILED);
}

/// A stopped daemon leaves its queue to the next one, which never gets a
/// result for this test and must not wait for it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_beside_its_run_costs_no_later_session_the_news() {
    for state in ["queued", "running"] {
        let (f, mut t) = begun(true);
        all(&f, &t, &[B], false, "listed");
        t.silent(&f);
        let held = if state == "queued" { A } else { D };
        t.hold(&format!("run-{held}"));
        if state == "queued" {
            t.force(&f, A);
            wait(|| t.status(&f)["observation"]["running"].as_bool() == Some(true));
        }
        t.force(&f, D);
        wait(|| phase(&f, &t) == state);
        f.service.unregister(&t.root, &t.id, end()).unwrap();
        assert_eq!(stored(&f, &t).1.as_deref(), Some("queued"), "{state}");
        t.release(&format!("run-{held}"));
        t.id = f.register();
        wait(|| t.status(&f)["observation"]["ready"].as_bool() == Some(true));
        assert_eq!(stored(&f, &t).1, None, "nothing waits for it, {state}");
        assert_eq!(stored(&f, &t), never(), "{state}");
        let new = session(&t, state);
        new.introduce(&f);
        news(&f, &[&t, &new], "after one start");
        again(&f, &mut t);
        assert_eq!(stored(&f, &t), never(), "{state}");
        let new = session(&t, &new.session);
        news(&f, &[&t, &new], "after two starts");
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn news_goes_on_beside_a_run_of_it() {
    let (f, t) = begun(true);
    all(&f, &t, &[B], false, "listed");
    t.silent(&f);
    t.hold(&format!("run-{D}"));
    t.force(&f, D);
    wait(|| phase(&f, &t) == "running");
    t.silent(&f);
    t.release(&format!("run-{D}"));
    wait(|| phase(&f, &t) == "unknown");
    assert_eq!(stored(&f, &t), never());
    news(&f, &[&t], "after its run");
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_link_that_comes_and_goes_takes_its_reason_along() {
    let (f, t) = begun(false);
    all(&f, &t, &[B], false, "listed");
    t.silent(&f);
    assert!(keyed(&f, &t));
    let new = session(&t, "new");
    new.introduce(&f);
    let sub = t.root.join("parts");
    for text in ["first", "second"] {
        link(&sub);
        fs::write(t.root.join("c.test.mjs"), format!("{PASS}// {text}")).unwrap();
        wait(|| stored(&f, &t) == never());
        news(&f, &[&t, &new], &format!("beside it, {text}"));
        unlink(&sub);
        fs::write(t.root.join("c.test.mjs"), format!("{PASS}// {text} gone")).unwrap();
        wait(|| stored(&f, &t) == (true, None, None));
        news(&f, &[&t, &new], &format!("without it, {text}"));
    }
}

const ENTRY_D: &str = "[app] d.test.mjs";

/// `d` is edited, and its run ends so.
fn ran(f: &Fixture, t: &Tree, outcome: &str, text: &str) {
    let row = || {
        let v = t.status(f);
        let rows = v["files"].as_array().unwrap();
        rows.iter().find(|r| r["path"] == D).unwrap().clone()
    };
    let before = row()["known"]["runId"].clone();
    super::told::fails(t, if outcome == "fail" { &[D] } else { &[] });
    fs::write(t.root.join(D), format!("{PASS}// {text}")).unwrap();
    wait(|| {
        let row = row();
        assert_eq!(row["current"], Value::Bool(false), "{row:?}");
        row["phase"] == "unknown" && row["known"]["runId"] != before
    });
    assert!(row()["known"][outcome].as_i64() > Some(0), "{:?}", row());
    assert_eq!(stored(f, t), never());
}

/// 032-875. An edit runs it, and each session hears its failure and its fix
/// once, as what a run saw. A later daemon takes neither for a result.
#[test]
#[ignore = "requires paired Node executables"]
fn its_own_failure_and_fix_are_told_once_and_kept_as_no_result() {
    let (f, mut t) = begun(true);
    all(&f, &t, &[B], false, "listed");
    t.silent(&f);
    session(&t, "new").introduce(&f);
    let hear = |t: &Tree, change: &str| {
        for t in [t, &session(t, "new")] {
            let text = told(t.batch(&f), change, ENTRY_D);
            assert!(text.contains("not a saved result"), "{text}");
            t.silent(&f);
        }
    };
    ran(&f, &t, "pass", "first");
    for t in [&t, &session(&t, "new")] {
        t.silent(&f);
    }
    for round in ["one", "two"] {
        ran(&f, &t, "fail", &format!("broken {round}"));
        hear(&t, FAILED);
        let start = session(&t, &format!("late {round}")).introduce(&f);
        assert!(start.contains("seen by a run at revision "), "{start}");
        assert!(!start.contains("identifiable"), "{start}");
        // The same failure again is no news.
        ran(&f, &t, "fail", &format!("still broken {round}"));
        t.silent(&f);
        again(&f, &mut t);
        assert_eq!(stored(&f, &t), never());
        t.silent(&f);
        ran(&f, &t, "pass", &format!("repaired {round}"));
        hear(&t, FIXED);
    }
    news(&f, &[&t, &session(&t, "new")], "beside it");
}

/// The file there changes, no other one. `d` fails and passes again with it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_by_a_file_of_a_nested_repository_is_told() {
    let reads = r#""graph":{"sub/x.mjs":["d.test.mjs"]}"#;
    let (f, mut t) = begun_with(reads, "sub", |sub| {
        repo::git(sub, &["init", "-q"]);
    });
    let entry = format!("  [app] {D}");
    all(&f, &t, &[B, D], false, "listed");
    t.silent(&f);
    assert!(keyed(&f, &t));
    assert_eq!(stored(&f, &t), (true, None, None));
    let turned = |t: &Tree, fail: bool, text: &str| {
        super::told::fails(t, if fail { &[D] } else { &[] });
        fs::write(
            t.root.join("sub/x.mjs"),
            format!("export default 1;// {text}"),
        )
        .unwrap();
        t.settled(&f, D, if fail { "fail" } else { "pass" });
    };
    turned(&t, true, "broken");
    told(t.batch(&f), FAILED, &entry);
    t.silent(&f);
    turned(&t, false, "repaired");
    told(t.batch(&f), FIXED, &entry);
    // While no engine looks.
    f.service.unregister(&t.root, &t.id, end()).unwrap();
    super::told::fails(&t, &[D]);
    fs::write(t.root.join("sub/x.mjs"), "export default 2;").unwrap();
    t.id = f.register();
    t.settled(&f, D, "fail");
    told(t.batch(&f), FAILED, &entry);
    turned(&t, false, "at last");
    told(t.batch(&f), FIXED, &entry);
    t.silent(&f);
}
