//! A new daemon, or a worktree registered again, starts with an empty `Pass`
//! and marks every file as changed at the current revision (032-1218).
use super::store::rows;
use squeal_code_pass::{pass::*, store::*};
use squeal_keys::files::ObjectFormat;
use std::collections::BTreeMap;

const FILES: usize = 40;
const PLAIN: &str = "function f(){return 1}";
const BRANCHY: &str = "function f(){return a && b}";
type Tree = BTreeMap<String, String>;

fn policy() -> Policy {
    Policy {
        threshold: 1,
        ..Default::default()
    }
}
fn tree() -> Tree {
    (0..FILES)
        .map(|i| (format!("f{i:02}.ts"), format!("{PLAIN} // {i}")))
        .collect()
}
fn source(text: &str) -> Option<Source> {
    Some(Source::bytes(text.as_bytes(), ObjectFormat::Sha1))
}
/// As `Sources::update` does at its first look: the files, and the stored paths.
fn start(db: &Store, w: &str, tree: &Tree, rev: i64) -> Pass {
    let mut pass = Pass::new(w, ObjectFormat::Sha1);
    for f in db.files(w).unwrap() {
        pass.update(&f.path, None, rev);
    }
    for (path, text) in tree {
        pass.update(path, source(text), rev);
    }
    pass
}
fn run_with(pass: &mut Pass, db: &Store, policy: &Policy, tree: &Tree, rev: i64) -> Option<Report> {
    pass.run(db, policy, rev, rev * 100, |path| {
        Read::Bytes(tree[path].clone().into_bytes())
    })
    .unwrap()
}
fn run(pass: &mut Pass, db: &Store, tree: &Tree, rev: i64) -> Report {
    run_with(pass, db, &policy(), tree, rev).unwrap()
}
fn seeded(tree: &Tree) -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut pass = start(&db, "w", tree, 1);
    assert_eq!(run(&mut pass, &db, tree, 1).mode, "first");
    (dir, db)
}
fn written(db: &Store, f: impl FnOnce()) -> u64 {
    let before = db.connection().total_changes();
    f();
    db.connection().total_changes() - before
}

#[test]
fn a_restart_writes_only_the_file_that_was_edited() {
    let mut tree = tree();
    let (_dir, db) = seeded(&tree);
    for rev in [2, 3] {
        tree.insert("f07.ts".into(), format!("{BRANCHY} // {rev}"));
        let mut pass = start(&db, "w", &tree, rev);
        let n = written(&db, || {
            let report = run(&mut pass, &db, &tree, rev);
            assert_eq!((report.mode, report.files, report.counted), ("edit", 1, 1));
            assert_eq!(report.transitions, usize::from(rev == 2));
        });
        assert!(n < 10, "{n} rows for one file");
    }
}

/// Every table must hold what a daemon that lived through it would hold,
/// revisions included.
#[test]
fn restarts_leave_the_rows_of_a_daemon_that_never_stopped() {
    let mut tree = tree();
    tree.insert("errors.ts".into(), "function f(){return 1".into());
    tree.insert("none.ts".into(), "export {};".into());
    tree.insert("big.ts".into(), " ".repeat(600_000));
    let (_live, live) = seeded(&tree);
    let (_dir, db) = seeded(&tree);
    let mut stayed = start(&live, "w", &tree, 1);
    assert!(run_with(&mut stayed, &live, &policy(), &tree, 1).is_none());
    let edit = |tree: &mut Tree, path: &str, text: &str| {
        tree.insert(path.into(), text.into());
    };
    let steps: [&dyn Fn(&mut Tree); 9] = [
        // Changed, to a failure.
        &|t| edit(t, "f01.ts", BRANCHY),
        // Added, one failing.
        &|t| {
            edit(t, "g1.ts", "const g=()=>a||b");
            edit(t, "g2.ts", "const g=()=>1");
        },
        // Deleted, a failure too.
        &|t| {
            t.remove("g1.ts").unwrap();
            t.remove("f02.ts").unwrap();
        },
        // Renamed with its failure.
        &|t| {
            let text = t.remove("f01.ts").unwrap();
            edit(t, "h.ts", &text);
        },
        // Only HEAD moved.
        &|_| (),
        // A blob that another file has.
        &|t| edit(t, "f03.ts", &format!("{PLAIN} // 4")),
        &|t| {
            edit(t, "errors.ts", PLAIN);
            edit(t, "big.ts", "function big(){return a||b}");
            edit(t, "none.ts", &" ".repeat(600_001));
        },
        // More than one part, so staged.
        &|t| {
            for i in 4..FILES {
                edit(t, &format!("f{i:02}.ts"), &format!("{BRANCHY} // {i}"));
            }
        },
        &|t| edit(t, "h.ts", PLAIN),
    ];
    for (step, rev) in steps.iter().zip(2..) {
        let before = tree.clone();
        step(&mut tree);
        for path in before.keys().filter(|p| !tree.contains_key(*p)) {
            stayed.update(path, None, rev);
        }
        for (path, text) in &tree {
            if before.get(path) != Some(text) {
                stayed.update(path, source(text), rev);
            }
        }
        let want = run(&mut stayed, &live, &tree, rev);
        let got = run(&mut start(&db, "w", &tree, rev), &db, &tree, rev);
        assert_eq!(got, want);
        assert_eq!(rows(db.connection()), rows(live.connection()), "{rev}");
    }
}

#[test]
fn rows_that_are_missing_or_damaged_are_written_again() {
    let tree = tree();
    let (_dir, whole) = seeded(&tree);
    run(&mut start(&whole, "w", &tree, 2), &whole, &tree, 2);
    let want = whole.states("w", "f05.ts").unwrap();
    let check = "(SELECT id FROM checks WHERE path='f05.ts')";
    let blob = "(SELECT blob FROM files WHERE path='f05.ts')";
    for damage in [
        "DELETE FROM files WHERE path='f05.ts'".to_owned(),
        "UPDATE files SET blob='x' WHERE path='f05.ts'".into(),
        "UPDATE files SET size=1 WHERE path='f05.ts'".into(),
        "UPDATE files SET too_big=1 WHERE path='f05.ts'".into(),
        "UPDATE files SET counter_version=0 WHERE path='f05.ts'".into(),
        format!("DELETE FROM states WHERE check_id={check}"),
        format!("UPDATE states SET blob='x' WHERE check_id={check}"),
        format!("UPDATE states SET value=9 WHERE check_id={check}"),
        format!("UPDATE states SET threshold=9 WHERE check_id={check}"),
        format!("UPDATE states SET outcome='unknown' WHERE check_id={check}"),
        format!("DELETE FROM counts WHERE blob={blob}"),
    ] {
        let (_dir, db) = seeded(&tree);
        assert_eq!(db.connection().execute(&damage, []).unwrap(), 1, "{damage}");
        let report = run(&mut start(&db, "w", &tree, 2), &db, &tree, 2);
        assert_eq!((report.mode, report.files), ("edit", 1), "{damage}");
        let mut got = db.states("w", "f05.ts").unwrap();
        assert_eq!(got.remove(0).counted_at, 2, "{damage}");
        let file = db.file("w", "f05.ts").unwrap().unwrap();
        assert_eq!(file.blob, want[0].blob, "{damage}");
        assert!(db.count(&file).unwrap().is_some(), "{damage}");
        assert!(db.uncounted("w").unwrap().is_empty(), "{damage}");
    }
}

/// The files row is written also when the bytes could not be read or counted.
/// The daemon that knew to try again is gone.
#[test]
fn a_file_that_was_left_uncounted_is_counted_after_a_restart() {
    for lost in [Read::Moved, Read::Failed("broken".into())] {
        let mut tree = tree();
        let (_dir, db) = seeded(&tree);
        tree.insert("f05.ts".into(), BRANCHY.into());
        let mut lost = Some(lost);
        let mut pass = start(&db, "w", &tree, 2);
        pass.run(&db, &policy(), 2, 200, |_| lost.take().unwrap())
            .unwrap()
            .unwrap();
        let file = db.file("w", "f05.ts").unwrap().unwrap();
        assert_eq!(Some(file.blob), source(BRANCHY).map(|s| s.blob));
        let report = run(&mut start(&db, "w", &tree, 3), &db, &tree, 3);
        assert_eq!((report.files, report.transitions), (1, 1));
        assert_eq!(db.states("w", "f05.ts").unwrap()[0].outcome, Outcome::Fail);
        assert_eq!(db.meta("uncountable:w").unwrap(), None);
    }
}

#[test]
fn a_real_recount_after_a_restart_is_complete() {
    let tree = tree();
    let raised = Policy {
        threshold: 2,
        ..policy()
    };
    let narrowed = Policy {
        max_file_bytes: 1_000,
        ..policy()
    };
    for (mode, policy, sql) in [
        ("threshold", raised, None),
        ("include", narrowed, None),
        (
            "counter",
            policy(),
            Some("UPDATE meta SET value=json_set(value,'$.counterVersion',0) WHERE key='pass:w'"),
        ),
        (
            "first",
            policy(),
            Some("DELETE FROM meta WHERE key='pass:w'"),
        ),
    ] {
        let (_dir, db) = seeded(&tree);
        if let Some(sql) = sql {
            assert_eq!(db.connection().execute(sql, []).unwrap(), 1);
        }
        let mut pass = start(&db, "w", &tree, 2);
        let report = run_with(&mut pass, &db, &policy, &tree, 2).unwrap();
        assert_eq!((report.mode, report.files), (mode, FILES));
        for path in tree.keys() {
            assert_eq!(db.states("w", path).unwrap()[0].counted_at, 2, "{path}");
        }
    }
}

#[test]
fn an_interrupted_pass_is_made_by_the_next_daemon() {
    let mut tree = tree();
    let (_dir, db) = seeded(&tree);
    for i in 0..FILES - 2 {
        tree.insert(format!("f{i:02}.ts"), format!("{BRANCHY} // {i}"));
    }
    db.connection()
        .execute_batch(
            "CREATE TEMP TRIGGER reject BEFORE UPDATE ON meta
             WHEN NEW.key = 'pass:w' BEGIN SELECT RAISE(ABORT, 'reject'); END;",
        )
        .unwrap();
    let mut pass = start(&db, "w", &tree, 2);
    let failed = pass.run(&db, &policy(), 2, 200, |path| {
        Read::Bytes(tree[path].clone().into_bytes())
    });
    assert!(matches!(failed, Err(RunError::Pass(_))));
    db.connection()
        .execute_batch("DROP TRIGGER reject")
        .unwrap();
    let staged = "SELECT count(*) FROM states WHERE worktree_id='w recount'";
    let staged = || -> i64 { db.connection().query_row(staged, [], |r| r.get(0)).unwrap() };
    assert_eq!(staged(), FILES as i64 - 2);
    let report = run(&mut start(&db, "w", &tree, 3), &db, &tree, 3);
    assert_eq!((report.files, report.transitions), (FILES - 2, FILES - 2));
    assert_eq!(staged(), 0);
    let (_dir, clean) = seeded(&tree);
    for path in tree.keys() {
        let outcome = |db: &Store| db.states("w", path).unwrap()[0].outcome;
        assert_eq!(outcome(&db), outcome(&clean), "{path}");
    }
}

#[test]
fn a_second_worktree_compares_with_its_own_rows() {
    let base = tree();
    let (_dir, db) = seeded(&base);
    let mut other = base.clone();
    other.insert("f01.ts".into(), BRANCHY.into());
    assert_eq!(
        run(&mut start(&db, "v", &other, 1), &db, &other, 1).mode,
        "first"
    );
    // Each now takes the content that the other has already.
    let report = run(&mut start(&db, "w", &other, 2), &db, &other, 2);
    assert_eq!(
        (report.files, report.counted, report.transitions),
        (1, 0, 1)
    );
    let report = run(&mut start(&db, "v", &base, 2), &db, &base, 2);
    assert_eq!(
        (report.files, report.counted, report.transitions),
        (1, 0, 1)
    );
    assert_eq!(db.states("w", "f01.ts").unwrap()[0].outcome, Outcome::Fail);
    assert_eq!(db.states("v", "f01.ts").unwrap()[0].outcome, Outcome::Pass);
}

/// Spec 015 D6: a file leaves the record of what git brought when the agent
/// changes it, and a restart is no change.
#[test]
fn what_git_brought_stays_known_over_a_restart() {
    let mut tree = tree();
    let (_dir, db) = seeded(&tree);
    tree.insert("f01.ts".into(), BRANCHY.into());
    let mut pass = start(&db, "w", &tree, 2);
    pass.committed("f01.ts");
    run(&mut pass, &db, &tree, 2);
    let pulled = || db.meta("pulled:w").unwrap();
    assert_eq!(pulled().unwrap(), r#"[["f01.ts",2]]"#);
    tree.insert("f02.ts".into(), BRANCHY.into());
    run(&mut start(&db, "w", &tree, 3), &db, &tree, 3);
    assert_eq!(pulled().unwrap(), r#"[["f01.ts",2]]"#);
    tree.insert("f01.ts".into(), PLAIN.into());
    run(&mut start(&db, "w", &tree, 4), &db, &tree, 4);
    assert_eq!(pulled(), None);
}
