//! 032-1319. How often the first judgement of a worktree writes a state.
use super::*;
use crate::code_pass::store::rows;
use rusqlite::Connection;

const QUIET: usize = 300;
const MANY: usize = 200;
/// What has no result, then the 400 results.
const PARTS: usize = 3;

/// `a.ts` and `many.ts` have failing functions and a record, `b.ts` waits for
/// its test and no test loads `c.ts`. The record does not say whether `m0` of
/// `many.ts` ran.
fn counted(db: &Store) {
    complexity(db, &mut Pass::new("w", ObjectFormat::Sha1), 1, TEXT);
    record(db, 0, 1, TEXT);
}
/// The first function of `many.ts` and of `c.ts` is another one in an edit.
fn complexity(db: &Store, pass: &mut Pass, revision: i64, first: &str) {
    let quiet: String = (1..QUIET)
        .map(|i| format!("function q{i}(){{}}\n"))
        .collect();
    let quiet = format!("{first}\n{quiet}");
    let many = many(first);
    let texts = [
        ("a.ts", TEXT),
        ("b.ts", TEXT),
        ("c.ts", quiet.as_str()),
        ("many.ts", many.as_str()),
    ];
    for (path, text) in texts {
        let file = Source::bytes(text.as_bytes(), ObjectFormat::Sha1);
        pass.update(path, Some(file), revision);
    }
    let read = |path: &str| {
        let (_, text) = texts.iter().find(|(p, _)| *p == path).unwrap();
        Read::Bytes(text.as_bytes().into())
    };
    pass.run(db, &Policy::default(), revision, revision, read)
        .unwrap();
}
fn many(first: &str) -> String {
    let text = |i| if i == 0 { first } else { TEXT };
    (0..MANY)
        .map(|i| format!("{}\n", text(i).replace("f()", &format!("m{i}()"))))
        .collect()
}
fn record(db: &Store, hit: i64, at: i64, first: &str) {
    let lines = 3 * MANY as i64;
    let mut bits = vec![255; lines as usize / 8];
    bits[0] = 0b1111_1000;
    let many = CoverageSource {
        path: "many.ts".into(),
        blob: Source::bytes(many(first).as_bytes(), ObjectFormat::Sha1).blob,
        covered: bits.iter().map(|b| if hit == 1 { *b } else { 0 }).collect(),
        lines: bits,
        functions: (4..lines)
            .step_by(3)
            .map(|line| [line, 0, line + 2, 0, hit])
            .collect(),
    };
    let blob = Source::bytes(TEXT.as_bytes(), ObjectFormat::Sha1).blob;
    let record = CoverageRecord {
        sources: vec![source(&blob, hit), many],
        unread: vec![],
    };
    db.put_parts("k", 4, &record, at).unwrap();
}
fn step(revision: i64) -> Step<'static> {
    let mut step = Step::new("w", revision, revision, 3.);
    load(&mut step, &["a.ts", "b.ts", "c.ts", "many.ts"], &[]);
    let test = |test_path, walk: &[usize], condition| Loader {
        project: "",
        test_path,
        condition,
        until: None,
        runner: None,
        walk: std::sync::Arc::new(walk.to_vec()),
    };
    step.tests = vec![
        test("a.test.ts", &[0, 3], Condition::Ready("k")),
        test("b.test.ts", &[1], Condition::Pending(Pending::Run)),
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
fn a_first_judgement_writes_a_state_without_a_result_once() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    counted(&db);
    watch(db.connection());
    let step = step(1);
    let batch = stages(&db, &step, usize::MAX);
    publish(&db, &batch);
    let row = |path: &str, w: &str, outcome: &str, n: i64| {
        (path.to_owned(), w.to_owned(), outcome.to_owned(), n)
    };
    assert_eq!(
        written(db.connection()),
        [
            row("a.ts", "w", "fail", 2),
            row("a.ts", "w recount", "fail", 2),
            row("b.ts", "w", "pending", 2),
            row("c.ts", "w", "unknown", 2 * QUIET as i64),
            row("many.ts", "w", "fail", 2 * MANY as i64 - 2),
            row("many.ts", "w", "unknown", 2),
            row("many.ts", "w recount", "fail", 2 * MANY as i64 - 2),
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
/// `parts` were written. In the other no step ran. Nothing in the store says
/// that a step was cut, so an older version also has only these rows to go by.
fn after_a_cut(dirs: &[tempfile::TempDir; 2], parts: usize, next: &Step, hit: i64) -> [Store; 2] {
    let dbs = (dirs.each_ref()).map(|dir| Store::create_scratch(dir.path()).unwrap());
    dbs.iter().for_each(counted);
    let before = metas(&dbs[0]);
    let cut = stages(&dbs[0], &step(1), parts);
    assert_eq!(cut.stages(), PARTS);
    assert_eq!(metas(&dbs[0]), before);
    let known = "SELECT count(*) FROM states WHERE worktree_id='w' AND measure!='complexity'
        AND outcome IN ('pass','fail')";
    let known = |db: &Store| -> i64 { db.connection().query_row(known, [], |r| r.get(0)).unwrap() };
    assert_eq!(known(&dbs[0]), 0, "a result before the publish");
    for db in &dbs {
        record(db, hit, 2, TEXT);
        let batch = stages(db, next, usize::MAX);
        publish(db, &batch);
        assert_eq!(batch.report().transitions, 0);
        // What waited before keeps the revision of the step that was cut, and
        // `m0` is unknown until its test ran. The parts under the reserved name
        // go with the next that are written.
        db.connection()
            .execute_batch(
                "UPDATE states SET outcome='pending' WHERE measure!='complexity'
                    AND check_id IN (SELECT id FROM checks WHERE qualified_name='m0');
                 UPDATE states SET counted_at=2, changed_at=2
                    WHERE measure!='complexity' AND outcome='pending';
                 DELETE FROM states WHERE worktree_id='w recount';",
            )
            .unwrap();
    }
    dbs
}
fn metas(db: &Store) -> Vec<String> {
    let mut all = db.connection().prepare("SELECT key FROM meta").unwrap();
    let keys = all.query_map([], |r| r.get(0)).unwrap();
    keys.collect::<Result<_, _>>().unwrap()
}

#[test]
fn a_first_judgement_that_was_cut_leaves_what_a_new_worktree_has() {
    type Change = fn(&mut Step);
    let changes: [(&str, i64, Change); 5] = [
        ("nothing", 0, |_| ()),
        // Each result of the step that was cut is another one now.
        ("the test runs the functions", 1, |_| ()),
        ("threshold", 0, |next| next.threshold = 100.),
        ("the test waits", 0, |next| {
            next.tests[0].condition = Condition::Pending(Pending::Run);
        }),
        ("check off", 0, |next| next.crap = false),
    ];
    for parts in 1..=PARTS {
        for (name, hit, change) in changes {
            let mut next = step(2);
            change(&mut next);
            let dirs = [(); 2].map(|()| tempfile::tempdir().unwrap());
            let dbs = after_a_cut(&dirs, parts, &next, hit);
            let found = dbs.map(|db| rows(db.connection()));
            assert!(found[0] == found[1], "{name}, {parts} parts");
        }
    }
}

/// A pending row is work that a checkpoint waits for.
#[test]
fn an_unknown_that_a_cut_left_is_not_pending_when_its_test_waits() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    counted(&db);
    stages(&db, &step(1), 1);
    let mut next = step(2);
    next.tests[0].condition = Condition::Pending(Pending::Run);
    publish(&db, &stages(&db, &next, usize::MAX));
    let states = db.states("w", "many.ts").unwrap();
    let m0 = (states.iter())
        .filter(|s| s.check.qualified_name == "m0" && s.measure != Measure::Complexity)
        .map(|s| s.outcome)
        .collect::<Vec<_>>();
    assert_eq!(m0, [Outcome::Unknown; 2]);
}

/// No row is left of the earlier content. The mark of the edit is written with
/// the results, so a state that gets it has to go with them.
#[test]
fn an_edit_after_the_cut_renews_and_marks_the_states_without_a_result() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut pass = Pass::new("w", ObjectFormat::Sha1);
    complexity(&db, &mut pass, 1, TEXT);
    record(&db, 0, 1, TEXT);
    stages(&db, &step(1), 1);
    let edit = TEXT.replace("||", "&&");
    complexity(&db, &mut pass, 2, &edit);
    record(&db, 0, 2, &edit);
    publish(&db, &stages(&db, &step(3), usize::MAX));
    let count = |sql: &str| -> i64 {
        let sql = format!(
            "SELECT count(*) FROM states s JOIN checks c ON c.id=check_id
             JOIN files f ON f.path=c.path WHERE measure!='complexity' AND {sql}"
        );
        db.connection().query_row(&sql, [], |r| r.get(0)).unwrap()
    };
    assert_eq!(count("outcome='unknown'"), 2 * QUIET as i64 + 2);
    assert_eq!(count("s.blob!=f.blob"), 0);
    let marked = "qualified_name='m0' AND outcome='unknown' AND edited_revision=2";
    assert_eq!(count(marked), 2);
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
    assert_eq!(db.connection().execute(sql, []).unwrap(), 2 * QUIET + 2);
    record(&db, 1, 2, TEXT);
    let states = || ["a.ts", "b.ts", "c.ts"].map(|path| db.states("w", path).unwrap());
    let before = states();
    let batch = stages(&db, &step(2), usize::MAX);
    assert!(batch.stages() > 1);
    assert_eq!(states(), before);
    publish(&db, &batch);
    let outcomes = |i: usize| (states()[i][1..].iter().map(|s| s.outcome)).collect::<Vec<_>>();
    assert_eq!(outcomes(0), [Outcome::Pass; 2]);
    assert_eq!(batch.report().transitions, 2 * MANY);
}
