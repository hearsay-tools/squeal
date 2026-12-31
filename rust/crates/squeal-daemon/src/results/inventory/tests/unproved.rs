//! 032-1223. The stable release writes `known_states` of its own and leaves the
//! witness, so after a way back no row of this worktree has a proof. Such a set
//! must not hide a result that is stored at the exact key. But it can be the
//! only record of a failure.
use super::*;
use crate::results::{apply, dormant, load, stored};
use squeal_engine::outcomes::Known;

const FILE: &str = "idle.js";
const RUN: &str = "0123456789abcdef0123456789abcdef-1";

fn file() -> TestFileRef {
    TestFileRef::new("app", FILE)
}

/// A run of `wt` at K, as the daemon records it.
fn ran(tx: &Transaction<'_>, wt: &str, outcome: Outcome) {
    let mut batch = late(FILE).with_run(RUN);
    batch.run.worktree = wt.into();
    let change = &mut batch.changes[0];
    for state in &mut change.states {
        state.outcome = outcome;
        if outcome == Outcome::Fail {
            state.summary = Some("red".into());
            state.fingerprint = Some("red".into());
            change.failures.insert(
                state.check.clone(),
                squeal_engine::outcomes::Failure {
                    text: squeal_keys::failure::failure_text(state.summary.as_ref(), &[])
                        .unwrap()
                        .into(),
                    location: None,
                },
            );
        }
    }
    batch.selection = to_string(&Value::Array(vec![stored::recorded(
        &file(),
        [(K, change.states.as_slice())].into_iter(),
        false,
    )]));
    apply(tx, &batch).unwrap();
}

/// What stable leaves in ROOT: its own observation, with one more check.
fn stable(tx: &Transaction<'_>, outcome: &str) {
    tx.execute_batch(&format!(
        "INSERT INTO checks VALUES (100,'test','app','{FILE}','more',NULL,NULL,NULL,0,1);
         INSERT OR REPLACE INTO main.known_states(worktree_id,check_id,outcome,validity,observed_at)
         SELECT 'root',id,CASE WHEN id=100 THEN '{outcome}' ELSE 'pass' END,'stale',9
         FROM checks WHERE test_path='{FILE}';"
    ))
    .unwrap();
}

fn database_with(ran_in: &str, outcome: Outcome) -> Connection {
    let mut db = database();
    let tx = db.transaction().unwrap();
    for wt in [ROOT, PEER] {
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES (?,'app',?,?,3,NULL)",
            [wt, FILE, K],
        )
        .unwrap();
    }
    ran(&tx, ran_in, outcome);
    tx.commit().unwrap();
    db
}

fn lookup(tx: &Transaction<'_>) -> HashMap<TestFileRef, Known> {
    dormant::lookup(tx, ROOT, &[(file(), K.into())]).unwrap()
}

fn outcomes(tx: &Transaction<'_>) -> Vec<(String, String)> {
    tx.prepare(
        "SELECT s.outcome,s.validity FROM known_states s JOIN checks c ON c.id=s.check_id
         WHERE s.worktree_id='root' AND c.test_path=? ORDER BY c.id",
    )
    .unwrap()
    .query_map([FILE], |r| Ok((r.get(0)?, r.get(1)?)))
    .unwrap()
    .collect::<Result<_>>()
    .unwrap()
}

#[test]
fn a_stored_pass_replaces_what_stable_left() {
    for ran_in in [ROOT, PEER] {
        let mut db = database_with(ran_in, Outcome::Pass);
        let tx = db.transaction().unwrap();
        stable(&tx, "pass");
        assert!(load(&tx, ROOT).unwrap().is_empty(), "nothing proves it");
        let found = lookup(&tx);
        assert_eq!(found.len(), 1, "{ran_in}");
        let (kept, news) = dormant::adopt(&tx, ROOT, &found, 4, 100).unwrap();
        assert!(kept.is_empty() && news.is_empty(), "{ran_in}");
        // The check that only stable saw is gone, and the set has its proof.
        let pass = ("pass".to_owned(), "current".to_owned());
        assert_eq!(outcomes(&tx), [pass.clone(), pass], "{ran_in}");
        let known = load(&tx, ROOT).unwrap();
        assert_eq!(known.len(), 1);
        assert_eq!(known[0].1.run.worktree, ran_in);
        assert_eq!(known[0].1.key.as_deref(), Some(K));
    }
}

/// It can be of this very content, under the key that stable has for it.
#[test]
fn a_failure_that_stable_saw_stays_until_a_run() {
    for ran_in in [ROOT, PEER] {
        let mut db = database_with(ran_in, Outcome::Pass);
        let tx = db.transaction().unwrap();
        stable(&tx, "pass");
        let found = lookup(&tx);
        assert_eq!(found.len(), 1);
        // Also one that came between the look and the writer.
        tx.execute(
            "UPDATE main.known_states SET outcome='fail' WHERE worktree_id='root' AND check_id=100",
            [],
        )
        .unwrap();
        let before = outcomes(&tx);
        assert!(lookup(&tx).is_empty(), "{ran_in}");
        let (kept, news) = dormant::adopt(&tx, ROOT, &found, 4, 100).unwrap();
        assert_eq!(kept, [(file(), None)], "{ran_in}");
        assert!(news.is_empty());
        assert_eq!(outcomes(&tx), before);
    }
}

#[test]
fn a_stored_failure_does_not_replace_a_pass_that_stable_saw() {
    for ran_in in [ROOT, PEER] {
        let mut db = database_with(ran_in, Outcome::Fail);
        let tx = db.transaction().unwrap();
        // Without a set of its own, the look finds it.
        let vacant = dormant::lookup(&tx, "new", &[(file(), K.into())]).unwrap();
        assert_eq!(vacant.len(), 1);
        stable(&tx, "pass");
        assert!(lookup(&tx).is_empty(), "{ran_in}");
        let (kept, news) = dormant::adopt(&tx, ROOT, &vacant, 4, 100).unwrap();
        assert_eq!(kept, [(file(), None)], "{ran_in}");
        assert!(news.is_empty());
        assert!(outcomes(&tx).iter().all(|(o, _)| o == "pass"));
    }
}

/// The look asks for no less than it does without a set in the way.
#[test]
fn a_result_without_all_proofs_does_not_replace_it_either() {
    for (sql, why) in [
        ("UPDATE runs SET test_files='[]'", "no digest of the set"),
        ("DELETE FROM runs", "no run"),
        ("UPDATE results SET key='k2'", "another key"),
        (
            "DELETE FROM results WHERE check_id=(SELECT max(check_id) FROM results)",
            "not whole",
        ),
    ] {
        let mut db = database_with(ROOT, Outcome::Pass);
        let tx = db.transaction().unwrap();
        stable(&tx, "pass");
        assert_eq!(lookup(&tx).len(), 1);
        assert!(tx.execute(sql, []).unwrap() > 0);
        assert!(lookup(&tx).is_empty(), "{why}");
    }
}
