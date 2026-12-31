//! 032-1057: the row of a file that runs again is current up to its new result.
use super::*;
use squeal_daemon::registration::evidence::{File, ResultRow, Run};
use squeal_engine::outcomes::{Check, Outcome, Provenance};
use squeal_scheduler::Phase;

/// The engine has a file open, with the failure "seen" at key `known`, and the
/// store has the failure "seen" as current at key K.
fn accepted(phase: Phase, known: &str, seen: &str) -> bool {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let w = Writers::open(&s).unwrap();
    let pin = startup(&s, &w, &e);
    let id = pin.key().identity().worktree_id.clone();
    let run = Run {
        key: Some(known.into()),
        run: Provenance {
            worktree: id.clone(),
            run_id: "R".into(),
            revision: 1,
            commit: None,
            dirty: false,
        },
        recorded_at: 54,
        remote: None,
        checks: vec![ResultRow {
            check: Check::Test("ok".into()),
            outcome: Outcome::Fail,
            fingerprint: Some(seen.into()),
        }],
    };
    write(&w, move |tx| {
        for sql in [
            "INSERT INTO revisions VALUES(?,1,10,NULL,0,'watch','[]')",
            "INSERT INTO main.test_file_keys VALUES(?,'app','x','K',1,NULL)",
            "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
                SELECT 1,'test','app','x','ok',0,1 WHERE ?!=''",
            "INSERT INTO main.known_states(worktree_id,check_id,outcome,fingerprint,validity)
                VALUES(?,1,'fail','seen','current')",
        ] {
            tx.execute(sql, [&id])?;
        }
        Ok(())
    });
    let ext = live(&s, &e, 50);
    let file = File {
        project: "app".into(),
        path: "x".into(),
        key: "K".into(),
        keyed: true,
        phase: Some(phase),
        known: Some(run),
        ..Default::default()
    };
    let fresh = snapshot_data(ext.worktree(), vec![file]);
    let status = snapshot(&s, StoreKind::Main, |tx| ext.status(tx, &pin, Some(&fresh)));
    let accepted = status.is_ok();
    if let Ok(status) = status {
        let files = &status.raw["testFileCounts"];
        assert_eq!(
            (files["current"].as_i64(), files["pending"].as_i64()),
            (Some(0), Some(1))
        );
    }
    w.close().unwrap();
    accepted
}

#[test]
fn only_the_result_that_the_engine_knows_may_be_current_beside_its_next_run() {
    assert!(accepted(Phase::Queued, "K", "seen"));
    assert!(!accepted(Phase::Queued, "K", "another"));
    assert!(!accepted(Phase::Queued, "old", "seen"));
    assert!(!accepted(Phase::Settled, "K", "seen"));
}
