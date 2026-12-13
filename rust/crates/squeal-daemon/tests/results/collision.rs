use squeal_daemon as daemon;
#[allow(dead_code)]
#[path = "../registration/fixture.rs"]
mod fixture;
use fixture::*;
use squeal_engine::outcomes::{Check, Outcome};
use squeal_json::JsString;
use squeal_scheduler::Phase;
use std::fs;

#[test]
#[ignore = "requires paired Node executables"]
fn colliding_names_leave_the_owner_available_and_the_file_unproved() {
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", true);
    let (pool, capacity) = single_slot(&repo);
    let owner = pool.start(settings(&repo.root)).unwrap();
    let path = repo.root.join("x.test.mjs");
    let file = || {
        owner
            .status(true, end())
            .unwrap()
            .detail
            .unwrap()
            .files
            .remove(0)
    };
    let replace = |source: &str| {
        let staged = repo.root.parent().unwrap().join("next");
        fs::write(&staged, source).unwrap();
        fs::rename(staged, &path).unwrap();
    };
    let edit = |other: &str| {
        let source = r#"import test from 'node:test';test("\ud800",()=>{throw Error('wrong')});test("SECOND",()=>{});"#;
        replace(&source.replace("SECOND", other));
    };
    assert!(owner.refresh(false, end()).unwrap().observation.ready);
    wait(|| file().current);
    let wt = file().known.unwrap().run.worktree;
    let restored = || repo.read(|tx| daemon::results::load(tx, &wt)).remove(0).1;
    for (revision, other) in [(1, r"\ud801"), (2, "�")] {
        edit(other);
        wait(|| {
            assert_eq!(repo.writer.stats().failures, 0);
            let obs = owner.last().unwrap();
            obs.ready
                && !obs.running
                && obs.revision == revision
                && file().known.is_some_and(|k| k.run.revision == revision)
        });
        let current = file();
        assert!(!current.current);
        assert_eq!(current.phase, Some(Phase::Unknown));
        let known = restored();
        assert_eq!(known.key, None);
        assert!(known.states.iter().all(|s| s.outcome == Outcome::Unknown));
        assert_eq!(current.known, Some(known));
        assert_eq!(owner.last().unwrap().notifications, 0);
        assert_eq!(capacity.usage(), Default::default());
        repo.read(|tx| {
            for sql in [
                "SELECT count(*) FROM results WHERE key=(SELECT key FROM test_file_keys)",
                "SELECT count(*) FROM known_states WHERE validity='current'",
                "SELECT count(*) FROM transitions",
                "SELECT count(*) FROM failure_texts",
            ] {
                assert_eq!(super::count(tx, sql), 0, "{sql}");
            }
            Ok(())
        });
    }

    // Remove only the collision. The same owner can now record the real
    // failure, including the original UTF-16 identity, and its recovery.
    edit("other");
    wait(|| owner.last().unwrap().notifications == 1 && file().current);
    let failed = restored();
    assert_eq!(
        failed.states[0].check,
        Check::Test(JsString::from_utf16(vec![0xd800]))
    );
    assert_eq!(failed.states[0].outcome, Outcome::Fail);
    assert_eq!(failed.states[1].outcome, Outcome::Pass);
    assert_eq!(file().known, Some(failed));
    replace(r#"import test from 'node:test';test("\ud800",()=>{});test("other",()=>{});"#);
    wait(|| owner.last().unwrap().notifications == 2 && file().current);
    assert!(restored().states.iter().all(|s| s.outcome == Outcome::Pass));
    assert_eq!(repo.writer.stats().failures, 0);
    assert!(!owner.retire(end()).unwrap().failed);
}
