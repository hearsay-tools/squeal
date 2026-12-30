//! 032-1177. No file witness, reusable key or cross-worktree setup outcome.
use super::*;
use squeal_json::{Value, array, object};

fn failed(message: &str) -> Value {
    object! {
        "end"=>"crashed", "durationMs"=>1, "failure"=> message,
        "startupFailure"=>object! {
            "projects"=>array!["p"], "testFiles"=>array![file().json()], "setupFile"=>Value::Null,
            "error"=>object!{"name"=>"Error", "message"=>message,"location"=>Value::Null,"phase"=>"setup"}
        },
        "completedFiles"=>array![],"fileErrors"=>array![],"results"=>array![]
    }
}

#[test]
fn a_setup_is_local_atomic_and_cleared_only_by_its_project_starting() {
    let mut db = store();
    let fail = failed("offline");
    let failure = by_runner(
        &mut db,
        "w",
        "key",
        "first",
        Completion::Report(&fail),
        &["p"],
        "vitest",
    );
    let tx = db.transaction().unwrap();
    let notes = results::apply(&tx, &failure).unwrap();
    tx.rollback().unwrap();
    assert_eq!(count(&db, "SELECT count(*) FROM known_states"), 0);
    assert_eq!(apply(&mut db, &failure), notes);
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].transition.check, Check::Setup);
    assert_eq!(notes[0].file.path, "");
    assert_eq!(notes[0].transition.kind, Kind::FirstSeenFail);
    let start = |project: &str| {
        object! {
            "end"=>"timed-out", "startedProjects"=>array![project], "durationMs"=>1,"failure"=>"timeout",
            "completedFiles"=>array![],"fileErrors"=>array![],"results"=>array![]
        }
    };
    for (id, wt, project, report, expected) in [
        ("same", "w", "p", fail.clone(), None),
        ("peer", "peer", "p", start("p"), None),
        ("other", "w", "other", start("other"), None),
        (
            "changed",
            "w",
            "p",
            failed("different"),
            Some(Kind::FailChanged),
        ),
        ("fix", "w", "p", start("p"), Some(Kind::FailToPass)),
        ("again", "w", "p", start("p"), None),
        ("broke", "w", "p", fail, Some(Kind::PassToFail)),
    ] {
        let b = by_runner(
            &mut db,
            wt,
            "key",
            id,
            Completion::Report(&report),
            &[project],
            "vitest",
        );
        let steps = apply(&mut db, &b);
        assert_eq!(
            steps.iter().map(|n| n.transition.kind).collect::<Vec<_>>(),
            expected.as_slice(),
            "{id}"
        );
    }
    assert!(history(&mut db, "w").is_empty());
    assert_eq!(count(&db, "SELECT count(*) FROM results"), 0);
    assert_eq!(count(&db, "SELECT count(*) FROM known_states"), 1);
    assert_eq!(
        text(&db, "SELECT summary FROM known_states"),
        "setup failed: offline"
    );
}
