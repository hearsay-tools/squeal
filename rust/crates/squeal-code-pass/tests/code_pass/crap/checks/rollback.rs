use super::*;
use squeal_json::{object, to_string};

const REJECT: &str = "CREATE TEMP TRIGGER reject BEFORE UPDATE ON meta
WHEN NEW.key = 'coverage:w' BEGIN SELECT RAISE(ABORT,'reject'); END;";

// Compare raw summary, evidence and notice strings, not just decoded fields.
const SNAPSHOT: &str = "SELECT json_array(
    (SELECT value FROM meta WHERE key='coverage:w'),
    (SELECT value FROM meta WHERE key='coverage:w:a.ts'),
    (SELECT value FROM meta WHERE key='coverageChange:w'),
    json((SELECT json_group_array(json_array(measure,outcome,value,threshold,blob,counted_at,changed_at)
        ORDER BY measure) FROM states)),
    (SELECT count(*) FROM transitions)) AS snapshot";

fn snapshot(db: &Store) -> String {
    db.connection()
        .query_row(SNAPSHOT, [], |r| r.get(0))
        .unwrap()
}

fn oracle(db: &Store, step: &Step, reverse: bool, trigger: &str) -> Option<String> {
    let mut measures = Vec::new();
    if step.crap {
        measures.push("crap");
    }
    if step.uncovered {
        measures.push("uncovered");
    }
    let config = object! {
        "keep" => measures, "reverse" => reverse, "threshold" => step.threshold,
        "exclude" => &step.exclude, "trigger" => trigger, "snapshotSql" => SNAPSHOT
    };
    let copy = db.path().with_file_name("pre-switch.sqlite");
    db.connection()
        .execute("VACUUM INTO ?", [copy.to_str().unwrap()])
        .unwrap();
    let script = r#"
        import { DatabaseSync } from 'node:sqlite';
        import { Connection } from './src/core/store/connection.ts';
        import { createCodeStore } from './src/core/code/store/store.ts';
        import { runCoverageStep } from './src/core/code/crap/step.ts';
        import { throws } from 'node:assert/strict';
        const {keep, reverse, threshold, exclude, trigger, snapshotSql} = CONFIG;
        const path = process.argv[1];
        const db = new DatabaseSync(path);
        const store = createCodeStore(new Connection(db), 1, path);
        const testFile = {project:'', path:'z.ts'};
        const main = {
            testFileKeys:{list:()=>[{testFile,key:'k',pending:null}]},
            results:{byKey:()=>[{check:{project:'',testPath:'z.ts'},outcome:'pass'}]},
        };
        const closures = {closure:()=>({paths:['a.ts']}), key:()=>'k'};
        const run = (revision, measures) => runCoverageStep({
            store, main, closures, worktreeId:'w', revision, now:()=>revision*10, threshold,
            settled:new Map(), writing:false, reseed:false,
            checks:{measures, exclude, excluded:path=>exclude.includes(path), children:false},
        });
        const snapshot = () => console.log(db.prepare(snapshotSql).get().snapshot);
        db.exec(trigger);
        throws(()=>run(2, keep), /reject/);
        snapshot();
        db.exec('DROP TRIGGER reject');
        for (const rev of [3,4]) {
            run(rev, reverse ? ['crap','uncovered'] : keep);
            snapshot();
        }
        store.close();
    "#
    .replace("CONFIG", &to_string(&config));
    tsx(&script, &copy)
}

fn run_trace(db: &Store, mut step: Step, reverse: bool, trigger: &str) -> Vec<String> {
    let expected = oracle(db, &step, reverse, trigger);
    db.connection().execute_batch(trigger).unwrap();
    assert!(step.run(db).unwrap_err().to_string().contains("reject"));
    let mut snapshots = vec![snapshot(db)];
    db.connection()
        .execute_batch("DROP TRIGGER reject")
        .unwrap();
    if reverse {
        step.crap = true;
        step.uncovered = true;
    }
    for rev in 3..=4 {
        step.revision = rev;
        step.at = rev * 10;
        step.run(db).unwrap();
        snapshots.push(snapshot(db));
    }
    if let Some(raw) = expected {
        let mut lines = raw.lines();
        for (i, state) in snapshots.iter().enumerate() {
            assert_eq!(state, lines.next().unwrap(), "revision {}", i + 2);
        }
        assert!(lines.next().is_none());
    }
    snapshots
}

fn rejected_switch(keep: Option<Measure>, reverse: bool) {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut step = judged(&db, true, true, 0);
    step.crap = keep == Some(Measure::Crap);
    step.uncovered = keep == Some(Measure::Uncovered);
    step.threshold = 3.;
    step.at = 20;
    let states = db.states("w", "a.ts").unwrap();
    assert_eq!(states.len(), 3);
    assert!(states[1..].iter().all(|s| s.outcome == Outcome::Fail));
    let prior = snapshot(&db);
    // The final step must compare against the intermediate summary, not
    // write the identical retained-check summary a second time.
    db.connection()
        .execute_batch(
            "CREATE TEMP TRIGGER duplicate BEFORE UPDATE ON meta
         WHEN NEW.key = 'coverage:w' AND OLD.value = NEW.value
         BEGIN SELECT RAISE(ABORT,'duplicate summary'); END;",
        )
        .unwrap();
    let snapshots = run_trace(&db, step, reverse, REJECT);
    assert_eq!(snapshots[0], prior);
    assert_eq!(snapshots[1], snapshots[2]);
    if reverse {
        assert_eq!(snapshots[1], prior);
    } else {
        let states = db.states("w", "a.ts").unwrap();
        assert_eq!(states.get(1).map(|s| s.measure), keep);
        assert_eq!(states.len(), 1 + usize::from(keep.is_some()));
        assert_eq!(
            db.meta("coverage:w:a.ts").unwrap().is_some(),
            keep.is_some()
        );
        assert!(
            db.meta("coverageChange:w")
                .unwrap()
                .unwrap()
                .contains(r#""revision":3"#)
        );
    }
}

#[test]
fn reject_crap_off_then_retry() {
    rejected_switch(Some(Measure::Uncovered), false);
}

#[test]
fn reject_crap_off_then_restore_both() {
    rejected_switch(Some(Measure::Uncovered), true);
}

#[test]
fn reject_uncovered_off_then_retry() {
    rejected_switch(Some(Measure::Crap), false);
}

#[test]
fn reject_uncovered_off_then_restore_both() {
    rejected_switch(Some(Measure::Crap), true);
}

#[test]
fn reject_all_off_then_retry_or_restore_both() {
    rejected_switch(None, false);
    rejected_switch(None, true);
}

#[test]
fn a_later_failed_recount_keeps_the_committed_removal_and_prior_evidence() {
    // Reject only the final judgment. The intermediate policy must already
    // be durable with the old threshold, even if the new one never commits.
    let trigger = "CREATE TEMP TRIGGER reject BEFORE UPDATE ON meta
        WHEN NEW.key = 'coverage:w' AND json_extract(NEW.value,'$.threshold') = 7
        BEGIN SELECT RAISE(ABORT,'reject'); END;";
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut step = judged(&db, true, true, 0);
    step.crap = true;
    step.at = 20;
    let evidence = db.meta("coverage:w:a.ts").unwrap();
    let snapshots = run_trace(&db, step, false, trigger);
    let intermediate = squeal_json::parse(&snapshots[0]).unwrap();
    assert!(
        intermediate[0]
            .as_str()
            .unwrap()
            .ends_with(r#""threshold":3,"checks":["crap"]}"#)
    );
    assert_eq!(intermediate[1].as_str(), evidence.as_deref());
    let notice = r#"{"revision":2,"at":20,"off":["uncovered"],"excluded":0}"#;
    assert_eq!(intermediate[2], notice);
    assert_eq!(db.meta("coverageChange:w").unwrap().unwrap(), notice);
}

#[test]
fn a_single_off_with_a_new_exclusion_retires_evidence_and_counts_the_file_once() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut step = judged(&db, true, true, 0);
    step.uncovered = true;
    step.at = 20;
    step.threshold = 3.;
    step.exclude.push("a.ts".into());
    let prior = snapshot(&db);
    let snapshots = run_trace(&db, step, false, REJECT);
    assert_eq!(snapshots[0], prior);
    assert_eq!(snapshots[1], snapshots[2]);
    assert!(db.meta("coverage:w:a.ts").unwrap().is_none());
    assert_eq!(db.states("w", "a.ts").unwrap().len(), 1);
    assert_eq!(
        db.meta("coverageChange:w").unwrap().unwrap(),
        r#"{"revision":3,"at":30,"off":["crap"],"excluded":1}"#
    );
}
