//! 032-1264: a named status of a worktree at rest, whose machine sleeps. It
//! compares what is published with the disk, as a hook does (032-1018), and
//! wakes nothing for that. Here `hold-start` is a machine whose wake takes long.
use super::status::{A, B, count, named, refresh};
use super::*;
use squeal_store::StoreKind;

const LIB: &str = "lib.mjs";

/// A lane where `a` imports [`LIB`] and has a pass, and `b` has no result.
fn listed() -> (Fixture, Tree) {
    let peer = json(
        r#"{"files":["a.test.mjs","b.test.mjs","c.test.mjs","d.test.mjs"],
        "graph":{"lib.mjs":["a.test.mjs"]},"trace":true,"imports":true}"#,
    );
    start_with(peer, &["app"], |s| {
        fs::write(s.root.join(LIB), "export default 1;").unwrap();
        // The lane reads its imports there.
        let home = s.root.parent().unwrap().join("lane");
        fs::create_dir(&home).unwrap();
        std::os::unix::fs::symlink(&s.root, home.join("repo")).unwrap();
    })
}

/// Its hosts close 3 s after the last work. From then on no lane connects.
fn rest(f: &Fixture, t: &Tree) {
    wait(|| rests(f, t));
    t.hold("start");
}

fn rests(f: &Fixture, t: &Tree) -> bool {
    let o = &t.status(f)["observation"];
    o["ready"].as_bool() == Some(true) && o["quiet"].as_bool() == Some(true) && o["hosts"] == 0
}

/// Whether a status calls `a` a current pass: the comparison, then the counts.
fn passes(f: &Fixture, t: &Tree) -> bool {
    let told = refresh(f, t);
    told.is_ok_and(|v| v["observation"]["ready"].as_bool() == Some(true))
        && count(f, t, named(A))["result"] == "pass"
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_status_proves_a_pass_at_rest_and_wakes_nothing() {
    let (f, t) = listed();
    rest(&f, &t);
    let log = || fs::read_to_string(t.home.join("calls")).unwrap();
    let before = log();
    for _ in 0..2 {
        let told = refresh(&f, &t).unwrap();
        let told = &told["observation"];
        assert_eq!(told["ready"].as_bool(), Some(true), "{told:?}");
        assert_eq!(told["quiet"].as_bool(), Some(false), "{told:?}");
        let a = count(&f, &t, named(A));
        assert_eq!((&a["result"], &a["total"]), (&"pass".into(), &1.into()));
        let b = count(&f, &t, named(B));
        assert_eq!((&b["result"], &b["total"]), (&"unknown".into(), &1.into()));
        assert!(rests(&f, &t));
    }
    assert_eq!(log(), before);
}

type Move = fn(&Fixture, &Tree);

/// Nothing that a wake would find different is a pass of before.
#[test]
#[ignore = "requires paired Node executables"]
fn a_status_at_rest_proves_nothing_after_a_change() {
    let moves: [(&str, Move); 8] = [
        ("the test", |_, t| {
            fs::write(t.root.join(A), format!("{PASS}// again")).unwrap()
        }),
        ("a file it imports", |_, t| {
            fs::write(t.root.join(LIB), "export default 2;").unwrap()
        }),
        ("deleted", |_, t| fs::remove_file(t.root.join(A)).unwrap()),
        ("a new test file", |_, t| {
            fs::write(t.root.join("new.test.mjs"), PASS).unwrap()
        }),
        ("an install", |_, t| {
            let lock = t.root.join("node_modules/.package-lock.json");
            let new =
                r#"{"lockfileVersion":3,"packages":{"node_modules/new":{"version":"2.0.0"}}}"#;
            fs::write(lock, new).unwrap()
        }),
        ("the configuration", |_, t| {
            let path = t.root.join("squeal.config.json");
            let text = fs::read_to_string(&path).unwrap();
            fs::write(path, text.replace("**/*.test.mjs", "**/[a-d].test.mjs")).unwrap()
        }),
        ("the commit", |_, t| {
            repo::git(&t.root, &["checkout", "-q", "other"])
        }),
        ("the machine, as another worktree found it", |f, _| {
            let path = f.service.scratch.database(StoreKind::Main).unwrap();
            let sql = "UPDATE meta SET value=json_set(value,'$.nodeVersion','v1.2.3')
                WHERE key LIKE 'remote-machine:%'";
            let db = rusqlite::Connection::open(path).unwrap();
            assert_eq!(db.execute(sql, []).unwrap(), 1);
        }),
    ];
    thread::scope(|scope| {
        for (what, change) in moves {
            scope.spawn(move || {
                let (f, t) = listed();
                if what == "the commit" {
                    let git = |args: &[&str]| repo::git(&t.root, args);
                    git(&["add", A]);
                    git(&["commit", "-qm", "good"]);
                    git(&["checkout", "-q", "-b", "other"]);
                    fs::write(t.root.join(A), format!("{PASS}// other")).unwrap();
                    git(&["commit", "-qam", "other"]);
                    git(&["checkout", "-q", "-"]);
                }
                t.request(&f, A);
                t.settled(&f, A, "pass");
                rest(&f, &t);
                assert!(passes(&f, &t), "{what}: no pass before");
                change(&f, &t);
                for _ in 0..2 {
                    assert!(!passes(&f, &t), "{what}");
                }
                wait(|| t.held("start") > 0);
            });
        }
    });
}
