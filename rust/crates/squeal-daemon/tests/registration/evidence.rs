use super::fixture::*;
use squeal_engine::outcomes::{Check, Outcome};
use std::fs;

#[test]
#[ignore = "requires paired Node executables"]
fn fresh_evidence_carries_actual_results_and_expires_with_its_owner() {
    let repo = Repo::live(
        "import test from 'node:test'; test('red',()=>{throw Error('fail')});test('green',()=>{});",
        true,
    );
    let pool = owners(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| h.last().is_ok_and(|o| o.notifications > 0));
    wait(|| h.last().unwrap().quiet);
    let quiet = h.hook_status(end()).unwrap();
    assert!(quiet.quiet && !quiet.fresh && !quiet.files[0].current && !quiet.files[0].keyed);
    assert_eq!(quiet.omitted, None);
    assert!(!h.recheck(&quiet, end()).unwrap());
    let proof = h.evidence(end()).unwrap();
    assert!(proof.fresh && proof.ready && !proof.quiet && !proof.refining);
    assert_eq!(proof.omitted, Some(0));
    let f = &proof.files[0];
    assert!(f.current && f.keyed && !f.required);
    assert_eq!(f.owner.as_deref(), Some("tests"));
    assert_eq!(f.path, "x.test.mjs");
    assert_eq!(f.project, "app");
    let run = f.known.as_ref().unwrap();
    assert_eq!(run.key.as_ref(), Some(&f.key));
    assert_eq!(run.run.run_id, format!("{}-1", h.incarnation()));
    assert!(
        run.checks
            .iter()
            .any(|c| c.outcome == Outcome::Fail && c.check == Check::Test("red".into()))
    );
    assert!(run.checks.iter().any(|c| c.outcome == Outcome::Pass));
    assert!(h.recheck(&proof, end()).unwrap());
    h.retire(end()).unwrap();
    assert!(h.evidence(end()).is_err());
    let next = pool.start(settings(&repo.root)).unwrap();
    assert!(!next.recheck(&proof, end()).unwrap());
    next.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn ignored_listing_withdrawal_invalidates_same_revision_even_after_revert() {
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", true);
    fs::write(repo.root.join(".gitignore"), "node_modules/\nother/*\n").unwrap();
    let dir = repo.root.join("other");
    fs::create_dir(&dir).unwrap();
    repo.fault_db()
        .execute(
            "INSERT INTO meta(key,value) VALUES ('observed.app',?)",
            [r#"{"x.test.mjs":["other/"]}"#],
        )
        .unwrap();
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| {
        h.hook_status(end())
            .unwrap()
            .files
            .first()
            .is_some_and(|f| f.phase == Some(squeal_scheduler::Phase::Settled))
    });
    let a = h.evidence(end()).unwrap();
    assert!(a.files[0].current);
    fs::write(dir.join("entry"), "new").unwrap();
    let b = h.evidence(end()).unwrap();
    assert_eq!(a.revision, b.revision);
    assert_ne!(a.files[0].key, b.files[0].key);
    assert!(a.withdrawals < b.withdrawals);
    fs::remove_file(dir.join("entry")).unwrap();
    let c = h.evidence(end()).unwrap();
    assert_eq!(a.revision, c.revision);
    assert_eq!(a.files[0].key, c.files[0].key);
    assert!(b.withdrawals < c.withdrawals);
    assert!(!h.recheck(&a, end()).unwrap());
    h.retire(end()).unwrap();
}
