//! 032-1319. How often the first judgement of a worktree writes a state.
use super::*;
use crate::code_pass::store::rows;
use rusqlite::Connection;

const QUIET: usize = 300;
/// What waits, then the 602 judged states.
const PARTS: usize = 4;

/// `a.ts` has a failing function and a record, `b.ts` waits for its test and
/// no test loads `c.ts`.
fn counted(db: &Store) {
    let quiet: String = (0..QUIET)
        .map(|i| format!("function q{i}(){{}}\n"))
        .collect();
    let texts = [("a.ts", TEXT), ("b.ts", TEXT), ("c.ts", quiet.as_str())];
    let mut pass = Pass::new("w", ObjectFormat::Sha1);
    for (path, text) in texts {
        let file = Source::bytes(text.as_bytes(), ObjectFormat::Sha1);
        pass.update(path, Some(file), 1);
    }
    let read = |path: &str| {
        let (_, text) = texts.iter().find(|(p, _)| *p == path).unwrap();
        Read::Bytes(text.as_bytes().into())
    };
    pass.run(db, &Policy::default(), 1, 1, read).unwrap();
    record(db, 0, 1);
}
fn record(db: &Store, hit: i64, at: i64) {
    let blob = Source::bytes(TEXT.as_bytes(), ObjectFormat::Sha1).blob;
    let record = CoverageRecord {
        sources: vec![source(&blob, hit)],
        unread: vec![],
    };
    db.put_parts("k", 4, &record, at).unwrap();
}
fn step(revision: i64) -> Step<'static> {
    let mut step = Step::new("w", revision, revision, 3.);
    load(&mut step, &["a.ts", "b.ts", "c.ts"], &[]);
    let test = |test_path, walk: usize, condition| Loader {
        project: "",
        test_path,
        condition,
        until: None,
        runner: None,
        walk: std::sync::Arc::new(vec![walk]),
    };
    step.tests = vec![
        test("a.test.ts", 0, Condition::Ready("k")),
        test("b.test.ts", 1, Condition::Pending(Pending::Run)),
    ];
    step
}
/// Every write of a state from here on.
fn watch(db: &Connection) {
    db.execute_batch(
        "CREATE TEMP TABLE written(w, id, measure, outcome);
         CREATE TEMP TRIGGER states_in AFTER INSERT ON main.states BEGIN
            INSERT INTO written VALUES (new.worktree_id, new.check_id, new.measure, new.outcome); END;
         CREATE TEMP TRIGGER states_up AFTER UPDATE ON main.states BEGIN
            INSERT INTO written VALUES (new.worktree_id, new.check_id, new.measure, new.outcome); END;",
    )
    .unwrap();
}
fn written(db: &Connection) -> Vec<(String, String, String, i64)> {
    db.prepare(
        "SELECT path, w, outcome, count(*) FROM written JOIN checks c ON c.id=written.id
         GROUP BY 1, 2, 3 ORDER BY 1, 2, 3",
    )
    .unwrap()
    .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
    .unwrap()
    .collect::<Result<_, _>>()
    .unwrap()
}
/// As the daemon does it: one transaction for each part. It can end early.
fn stages(db: &Store, step: &Step, parts: usize) -> Batch {
    let mut memory = Memory::default();
    let snapshot = {
        let tx = db.connection().unchecked_transaction().unwrap();
        let plan = step.read(&mut memory, &tx).unwrap().plan(&mut memory);
        plan.read(&tx).unwrap()
    };
    let batch = snapshot.compute().unwrap();
    for i in 0..batch.stages().min(parts) {
        let tx = db.connection().unchecked_transaction().unwrap();
        batch.stage(&tx, i).unwrap();
        tx.commit().unwrap();
    }
    batch
}
fn publish(db: &Store, batch: &Batch) {
    for i in 0..=batch.cleanups() {
        let tx = db.connection().unchecked_transaction().unwrap();
        match i {
            0 => batch.publish(&tx).unwrap(),
            _ => batch.cleanup(&tx).unwrap(),
        }
        tx.commit().unwrap();
    }
}

#[test]
fn a_first_judgement_writes_each_state_once() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    counted(&db);
    watch(db.connection());
    let step = step(1);
    let batch = stages(&db, &step, usize::MAX);
    publish(&db, &batch);
    let row = |path: &str, outcome: &str, n: i64| {
        (path.to_owned(), "w".to_owned(), outcome.to_owned(), n)
    };
    assert_eq!(
        written(db.connection()),
        [
            row("a.ts", "fail", 2),
            row("b.ts", "pending", 2),
            row("c.ts", "unknown", 2 * QUIET as i64)
        ]
    );
    let outcomes = |path: &str| {
        let states = db.states("w", path).unwrap();
        (states.iter().filter(|s| s.measure != Measure::Complexity))
            .map(|s| s.outcome)
            .collect::<Vec<_>>()
    };
    assert_eq!(outcomes("a.ts"), [Outcome::Fail; 2]);
    assert_eq!(outcomes("b.ts"), [Outcome::Pending; 2]);
    assert_eq!(outcomes("c.ts"), vec![Outcome::Unknown; 2 * QUIET]);
}

/// Two stores after the step `next`. In the first a step ended before it, when
/// `parts` were written. In the other no step ran.
fn after_a_cut(dirs: &[tempfile::TempDir; 2], parts: usize, next: &Step) -> [Store; 2] {
    let dbs = (dirs.each_ref()).map(|dir| Store::create_scratch(dir.path()).unwrap());
    dbs.iter().for_each(counted);
    let cut = stages(&dbs[0], &step(1), parts);
    assert_eq!(cut.stages(), PARTS);
    assert!(dbs[0].meta("coverage:w").unwrap().is_none());
    for db in &dbs {
        let batch = stages(db, next, usize::MAX);
        publish(db, &batch);
        assert_eq!(batch.report().transitions, 0);
    }
    dbs
}
fn dirs() -> [tempfile::TempDir; 2] {
    [(); 2].map(|()| tempfile::tempdir().unwrap())
}

#[test]
fn a_first_judgement_that_was_cut_leaves_what_a_new_worktree_has() {
    type Change = fn(&mut Step);
    let changes: [(&str, Change); 4] = [
        ("nothing", |_| ()),
        ("threshold", |next| next.threshold = 100.),
        ("test", |next| {
            next.tests[0].condition = Condition::Pending(Pending::Run);
        }),
        ("check off", |next| next.crap = false),
    ];
    for parts in 2..=PARTS {
        for (name, change) in changes {
            let mut next = step(2);
            change(&mut next);
            let dirs = dirs();
            let found = after_a_cut(&dirs, parts, &next).map(|db| rows(db.connection()));
            assert!(found[0] == found[1], "{name}, {parts} parts");
        }
    }
}

/// Only what waits was written. It keeps the revision it was seeded at.
#[test]
fn a_first_judgement_that_was_cut_before_its_states_is_quiet() {
    let dirs = dirs();
    let [cut, new] = after_a_cut(&dirs, 1, &step(2));
    let states = |db: &Store, path| db.states("w", path).unwrap();
    for path in ["a.ts", "c.ts"] {
        assert_eq!(states(&cut, path), states(&new, path));
    }
    let at = |db| states(db, "b.ts")[1].counted_at;
    assert_eq!((at(&cut), at(&new)), (1, 2));
}

/// The summary went, by an older version or by hand, and the states stayed.
#[test]
fn old_states_without_a_summary_are_no_first_judgement() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    counted(&db);
    publish(&db, &stages(&db, &step(1), usize::MAX));
    db.set_meta("coverage:w", None).unwrap();
    // Very many change now.
    let sql = "UPDATE states SET outcome='pass' WHERE outcome='unknown'";
    assert_eq!(db.connection().execute(sql, []).unwrap(), 2 * QUIET);
    record(&db, 1, 2);
    let states = || ["a.ts", "b.ts", "c.ts"].map(|path| db.states("w", path).unwrap());
    let before = states();
    let batch = stages(&db, &step(2), usize::MAX);
    assert!(batch.stages() > 1);
    assert_eq!(states(), before);
    publish(&db, &batch);
    let outcomes = |i: usize| (states()[i][1..].iter().map(|s| s.outcome)).collect::<Vec<_>>();
    assert_eq!(outcomes(0), [Outcome::Pass; 2]);
    assert_eq!(batch.report().transitions, 2);
}
