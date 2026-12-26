//! 032-767: a test that imports from a nested repository keeps no result.
//! The news of every other test must not wait for it.
use super::settling::tree::*;
use super::told::all;
use super::*;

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
    "no result of it is saved: it imports sub/x.mjs, a file of the nested repository sub";

/// `d` imports `sub/x.mjs`, and `sub` is a repository if `nested`.
fn begun(nested: bool) -> (Fixture, Tree) {
    let peer = json(
        r#"{"files":["a.test.mjs","b.test.mjs","c.test.mjs","d.test.mjs"],
        "graph":{"sub/x.mjs":["d.test.mjs"]}}"#,
    );
    start_with(peer, &["app"], |s| {
        let sub = s.root.join("sub");
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("x.mjs"), "export default 1;").unwrap();
        if nested {
            repo::git(&sub, &["init", "-q"]);
        }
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
fn a_failure_and_its_fix_are_told_beside_a_nested_repository() {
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
fn a_repository_that_comes_and_goes_takes_its_reason_along() {
    let (f, t) = begun(false);
    all(&f, &t, &[B], false, "listed");
    t.silent(&f);
    assert!(keyed(&f, &t));
    let new = session(&t, "new");
    new.introduce(&f);
    let sub = t.root.join("sub");
    for text in ["first", "second"] {
        repo::git(&sub, &["init", "-q"]);
        fs::write(t.root.join("c.test.mjs"), format!("{PASS}// {text}")).unwrap();
        wait(|| stored(&f, &t) == never());
        news(&f, &[&t, &new], &format!("beside it, {text}"));
        fs::remove_dir_all(sub.join(".git")).unwrap();
        fs::write(t.root.join("c.test.mjs"), format!("{PASS}// {text} gone")).unwrap();
        wait(|| stored(&f, &t) == (true, None, None));
        news(&f, &[&t, &new], &format!("without it, {text}"));
    }
}
