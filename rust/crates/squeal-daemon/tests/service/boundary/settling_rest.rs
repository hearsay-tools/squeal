//! 032-1264: a named status of a worktree at rest, whose machine sleeps. It
//! compares what is published with the disk, as a hook does (032-1018), and
//! wakes nothing for that. Here `hold-start` is a machine whose wake takes long.
use super::status::{A, B, count, named};
use super::*;
use crate::socket::{Checkpoint, Explicit};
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

/// What a status asks first. Some: the number of a comparison at rest. None: it
/// is listed again, in the same call.
fn compare(f: &Fixture, t: &Tree) -> Result<Option<i64>, Refusal> {
    let request = Request::Refresh {
        root: t.root.clone(),
        registration: t.id.clone(),
        files: false,
        rest: true,
    };
    let reply = f.service.dispatch(request, soon())?;
    let o = &reply["observation"];
    assert_eq!(o["ready"].as_bool(), Some(true));
    assert_eq!(o["quiet"].as_bool(), Some(false));
    Ok(o["rest"].as_i64())
}
fn soon() -> Instant {
    Instant::now() + Duration::from_millis(1_500)
}

fn told(f: &Fixture, t: &Tree, name: &str, rest: Option<i64>) -> Value {
    let query = Checkpoint {
        rest,
        ..named(name)
    };
    count(f, t, query)["result"].clone()
}

/// Whether a status calls `a` a current pass: by a comparison, or by the listing
/// that comes when that is refused.
fn passes(f: &Fixture, t: &Tree) -> bool {
    compare(f, t).is_ok_and(|rest| told(f, t, A, rest) == "pass")
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_status_proves_a_pass_at_rest_and_wakes_nothing() {
    let (f, t) = listed();
    rest(&f, &t);
    let log = || fs::read_to_string(t.home.join("calls")).unwrap();
    let before = log();
    for _ in 0..2 {
        let number = compare(&f, &t).unwrap();
        assert!(number.is_some());
        assert_eq!(told(&f, &t, A, number), "pass");
        assert_eq!(told(&f, &t, B, number), "unknown");
        assert!(rests(&f, &t));
    }
    assert_eq!(log(), before);
}

/// Who has not compared sees no result, however soon after somebody who has.
/// An edit ends the number of the one who has.
#[test]
#[ignore = "requires paired Node executables"]
fn a_read_at_rest_without_its_own_comparison_tells_no_pass() {
    let (f, t) = listed();
    rest(&f, &t);
    let page = |rest| {
        let revision = t.status(&f)["observation"]["revision"].as_i64().unwrap();
        let action = Explicit::Page {
            revision,
            offset: 0,
            rest,
        };
        let request = Request::Explicit {
            root: t.root.clone(),
            registration: t.id.clone(),
            action,
        };
        f.service.dispatch(request, end())
    };
    assert_eq!(told(&f, &t, A, None), "unknown");
    let number = compare(&f, &t).unwrap();
    assert_eq!(told(&f, &t, A, number), "pass");
    assert!(page(number).is_ok());
    for other in [None, number.map(|n| n + 1)] {
        assert_eq!(told(&f, &t, A, other), "unknown", "{other:?}");
        assert_eq!(page(other).unwrap_err(), Refusal::Busy, "{other:?}");
    }
    // Two readers at once each have their own. Another worktree's is no number here.
    let second = compare(&f, &t).unwrap();
    assert_ne!(number, second);
    assert_eq!(told(&f, &t, A, number), "pass");
    assert_eq!(told(&f, &t, A, second), "pass");
    let (g, u) = listed();
    rest(&g, &u);
    let foreign = compare(&g, &u).unwrap();
    assert_eq!(told(&g, &u, A, foreign), "pass");
    assert_eq!(told(&f, &t, A, foreign), "unknown");
    assert!(rests(&f, &t));
    // Another reader finds the edit. The first one's number is worth nothing.
    fs::write(t.root.join(LIB), "export default 2;").unwrap();
    assert!(compare(&f, &t).is_err());
    assert_eq!(told(&f, &t, A, number), "unknown");
    assert!(page(number).is_err());
}

/// A wake ends every number, also when it finds everything as it was.
#[test]
#[ignore = "requires paired Node executables"]
fn a_number_of_the_rest_before_is_worth_nothing() {
    let (f, t) = listed();
    rest(&f, &t);
    let old = compare(&f, &t).unwrap();
    assert_eq!(told(&f, &t, A, old), "pass");
    t.release("start");
    t.force(&f, B);
    t.settled(&f, B, "pass");
    rest(&f, &t);
    assert_eq!(told(&f, &t, A, old), "unknown");
    let new = compare(&f, &t).unwrap();
    assert_eq!(told(&f, &t, A, new), "pass");
}

/// What the clone has of the machines, as a worktree that connects writes it.
fn machine(f: &Fixture, sql: &str) {
    let path = f.service.scratch.database(StoreKind::Main).unwrap();
    let db = rusqlite::Connection::open(path).unwrap();
    let sql = format!("{sql} WHERE key LIKE 'remote-machine:%'");
    assert_eq!(db.execute(&sql, []).unwrap(), 1);
}
const MOVED: &str = "UPDATE meta SET value=json_set(value,'$.nodeVersion','v1.2.3')";

/// Another worktree found another Node there while this one still had its list
/// of before, or nobody knows any more what the machine is.
#[test]
#[ignore = "requires paired Node executables"]
fn a_machine_that_is_not_known_to_be_as_listed_proves_nothing_at_rest() {
    thread::scope(|scope| {
        for (sql, at_rest) in [
            (MOVED, false),
            ("DELETE FROM meta", false),
            ("DELETE FROM meta", true),
        ] {
            scope.spawn(move || {
                let (f, t) = listed();
                if !at_rest {
                    assert!(!rests(&f, &t), "it rests too soon for this test");
                    machine(&f, sql);
                }
                rest(&f, &t);
                if at_rest {
                    assert!(passes(&f, &t));
                    machine(&f, sql);
                }
                assert!(!passes(&f, &t), "{sql}, at rest {at_rest}");
            });
        }
    });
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
            machine(f, MOVED)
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
