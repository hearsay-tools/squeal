//! 032-1319. How often the first judgement of a worktree writes a state.
use super::*;
use rusqlite::Connection;

const QUIET: usize = 130;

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
    let blob = Source::bytes(TEXT.as_bytes(), ObjectFormat::Sha1).blob;
    let record = CoverageRecord {
        sources: vec![source(&blob, 0)],
        unread: vec![],
    };
    db.put_parts("k", 4, &record, 1).unwrap();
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
fn written(db: &Connection) -> Vec<(String, String, String, usize)> {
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
/// As the daemon does it: one transaction for each part.
fn stages(db: &Store, step: &Step) -> Batch {
    let mut memory = Memory::default();
    let snapshot = {
        let tx = db.connection().unchecked_transaction().unwrap();
        let plan = step.read(&mut memory, &tx).unwrap().plan(&mut memory);
        plan.read(&tx).unwrap()
    };
    let batch = snapshot.compute().unwrap();
    for i in 0..batch.stages() {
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
fn only_a_function_that_is_not_judged_yet_is_written_as_pending() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    counted(&db);
    watch(db.connection());
    let step = step(1);
    let batch = stages(&db, &step);
    publish(&db, &batch);
    let pending: Vec<_> = (written(db.connection()).into_iter())
        .filter(|row| row.2 == "pending")
        .collect();
    assert_eq!(pending, [("b.ts".into(), "w".into(), "pending".into(), 2)]);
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

#[test]
fn a_first_judgement_that_was_cut_is_quiet_when_it_is_made_again() {
    let dirs = [(); 2].map(|()| tempfile::tempdir().unwrap());
    let dbs = dirs
        .each_ref()
        .map(|d| Store::create_scratch(d.path()).unwrap());
    dbs.iter().for_each(counted);
    // The one is cut before it is published, the other never ran.
    let cut = stages(&dbs[0], &step(1));
    assert!(!cut.is_empty());
    let mut found = vec![];
    for db in &dbs {
        let step = step(2);
        let batch = stages(db, &step);
        publish(db, &batch);
        assert_eq!(batch.report().transitions, 0);
        let states = db.states("w", "a.ts").unwrap();
        assert!(states[1..].iter().all(|s| s.outcome == Outcome::Fail));
        assert!(db.history("w", &states[0].check).unwrap().is_empty());
        let rows = ["a.ts", "b.ts", "c.ts"].map(|path| db.states("w", path).unwrap());
        let left = "SELECT count(*) FROM states WHERE worktree_id != 'w'";
        let left: i64 = db.connection().query_row(left, [], |r| r.get(0)).unwrap();
        found.push((rows, db.meta("coverage:w").unwrap(), left));
    }
    // What still waits was seeded by the first step.
    assert_eq!(
        (found[0].0[1][1].counted_at, found[1].0[1][1].counted_at),
        (1, 2)
    );
    assert_eq!(
        (&found[0].0[0], &found[0].0[2]),
        (&found[1].0[0], &found[1].0[2])
    );
    assert_eq!((&found[0].1, found[0].2), (&found[1].1, 0));
}
