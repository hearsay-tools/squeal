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

#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_and_its_fix_are_told_beside_a_nested_repository() {
    let peer = json(
        r#"{"files":["a.test.mjs","b.test.mjs","c.test.mjs","d.test.mjs"],
        "graph":{"sub/x.mjs":["d.test.mjs"]}}"#,
    );
    let (f, t) = start_with(peer, &["app"], |s| {
        let sub = s.root.join("sub");
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("x.mjs"), "export default 1;").unwrap();
        repo::git(&sub, &["init", "-q"]);
    });
    // Its key is one that no hook may use, in the engine and in the store.
    let handle = t.handle(&f);
    let fresh = handle.fresh(end()).unwrap();
    let outside = fresh.files.iter().find(|f| f.path == "d.test.mjs");
    assert!(!outside.unwrap().keyed);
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
