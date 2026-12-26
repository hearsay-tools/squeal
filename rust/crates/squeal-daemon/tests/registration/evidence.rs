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
    assert_eq!(quiet.growth, None);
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
    // The new failure has run once more by now.
    assert_eq!(run.run.run_id, format!("{}-2", h.incarnation()));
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

#[test]
#[ignore = "requires paired Node executables"]
fn required_groups_request_lookup_misses_not_named_batches_or_unrelated_files() {
    use squeal_scheduler::{Kind, Phase};
    use std::{io::ErrorKind, thread, time::Instant};
    let repo = Repo::live(BLOCK, false);
    let config = repo.root.join("squeal.config.json");
    let policy = fs::read_to_string(&config).unwrap().replacen(
        '{',
        r#"{
        "stop":{"requireSlowSuite":true},
        "slow":{"include":["**/slow.test.mjs"]},
        "checks":[{"name":"suite","runner":"nodeTest","tests":["**/x.test.mjs"],"at":"stop"}],"#,
        1,
    );
    fs::write(config, policy).unwrap();
    for name in ["slow.test.mjs", "other.test.mjs"] {
        fs::write(
            repo.root.join(name),
            "import test from 'node:test';test('works',()=>{});",
        )
        .unwrap();
    }
    let (pool, capacity) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    let before = h.evidence(end()).unwrap();
    assert_eq!(before.files.len(), 3);
    assert!(before.files.iter().map(|f| f.path.as_str()).eq([
        "other.test.mjs",
        "slow.test.mjs",
        "x.test.mjs"
    ]));
    assert!(
        before
            .files
            .iter()
            .all(|f| f.keyed && f.phase.is_none() && !f.current)
    );
    for (name, owner) in [
        ("x.test.mjs", "suite"),
        ("slow.test.mjs", "slow"),
        ("other.test.mjs", "tests"),
    ] {
        let file = before.files.iter().find(|f| f.path == name).unwrap();
        assert_eq!(file.owner.as_deref(), Some(owner));
        assert_eq!(file.required, owner != "tests");
    }
    assert_eq!(
        h.request_groups(&["suite"], Instant::now())
            .unwrap_err()
            .kind(),
        ErrorKind::TimedOut
    );
    for names in [&[][..], &["suite", "missing"], &["lint"], &["tests"]] {
        assert!(h.request_groups(names, end()).is_err());
    }
    h.nudge_pending(end()).unwrap();
    assert!(h.recheck(&before, end()).unwrap());
    assert_eq!(
        h.request_groups(&["slow", "suite", "suite"], end())
            .unwrap(),
        2
    );
    wait(|| h.temp().join("starts").exists());
    let pending = h.hook_status(end()).unwrap();
    assert!(!pending.fresh);
    let running = pending
        .files
        .iter()
        .find(|f| f.path == "x.test.mjs")
        .unwrap();
    assert!(matches!(running.phase, Some(Phase::Running(_))));
    assert_eq!(running.tier, Some(Kind::Slow));
    assert_eq!(capacity.usage().unleased, 1);
    assert!(
        pending
            .files
            .iter()
            .any(|f| f.required && f.phase == Some(Phase::Queued))
    );
    // Join instead of duplicating a run. A refresh during a held flight cannot
    // report fresh discovery, but inspection and competing calls keep working.
    assert_eq!(h.request_groups(&["suite"], end()).unwrap(), 1);
    let other = h.clone();
    let refresh = thread::spawn(move || other.evidence(end()).unwrap());
    wait(|| h.hook_status(end()).unwrap().refining);
    let busy = h.hook_status(end()).unwrap();
    assert!(!busy.ready && !busy.fresh && busy.files.iter().all(|f| !f.current));
    assert_eq!(
        h.refresh(false, end()).unwrap_err().kind(),
        ErrorKind::WouldBlock
    );
    assert_eq!(
        h.request_groups(&["suite"], end()).unwrap_err().kind(),
        ErrorKind::WouldBlock
    );
    fs::write(h.temp().join("go"), "").unwrap();
    assert!(refresh.join().unwrap().fresh);
    wait(|| {
        h.hook_status(end())
            .unwrap()
            .files
            .iter()
            .filter(|f| f.phase == Some(Phase::Settled))
            .count()
            == 2
    });
    let final_read = h.evidence(end()).unwrap();
    assert!(final_read.files.iter().all(|f| f.required == f.current));
    for (name, expected) in [
        ("slow.test.mjs", Outcome::Pass),
        ("x.test.mjs", Outcome::Fail),
    ] {
        let file = final_read.files.iter().find(|f| f.path == name).unwrap();
        let run = file.known.as_ref().unwrap();
        assert!(file.current && file.keyed && run.key.as_ref() == Some(&file.key));
        assert!(
            run.checks
                .iter()
                .any(|c| c.check == Check::Test("works".into()) && c.outcome == expected)
        );
    }
    assert!(
        final_read
            .files
            .iter()
            .find(|f| f.path == "other.test.mjs")
            .unwrap()
            .known
            .is_none()
    );
    assert_eq!(h.request_groups(&["suite", "slow"], end()).unwrap(), 0);
    assert_eq!(fs::read(h.temp().join("starts")).unwrap(), b"x");
    h.retire(end()).unwrap();
    assert!(h.nudge_pending(end()).is_err());
    assert!(h.request_groups(&["suite"], end()).is_err());
}

#[test]
#[ignore = "requires paired Node executables"]
fn same_path_in_different_projects_keeps_store_order_not_discovery_order() {
    let repo = Repo::live(BLOCK, false);
    let config = repo.root.join("squeal.config.json");
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    fs::write(
        config,
        format!(
            r#"{{"coverage":{{"enabled":false}},"nodeTest":[
        {{"name":"z","node":"{node}","include":["**/*.test.mjs"]}},
        {{"name":"a","node":"{node}","include":["**/*.test.mjs"]}}]}}"#
        ),
    )
    .unwrap();
    let pool = owners(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    let files = h.evidence(end()).unwrap().files;
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].project, "a");
    assert_eq!(files[1].project, "z");
    assert_eq!(files[0].path, files[1].path);
    assert_ne!(files[0].key, files[1].key);
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn policy_is_the_settled_object_pinned_with_the_inventory() {
    use squeal_json::Value;
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", false);
    let pool = owners(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    let before = h.evidence(end()).unwrap();
    assert_eq!(
        before.growth,
        Some(repo.read(squeal_daemon::inventory::stamp))
    );
    assert!(before.policy().get("runner").is_some()); // supplied by the loader
    let path = repo.root.join("squeal.config.json");
    let edited = fs::read_to_string(&path).unwrap().replacen(
        '{',
        r#"{"stop":{"requireSlowSuite":true},"#,
        1,
    );
    fs::write(path, edited).unwrap();
    assert!(!h.recheck(&before, end()).unwrap());
    let after = h.evidence(end()).unwrap();
    assert_eq!(
        before.policy().get("stop").unwrap()["requireSlowSuite"],
        Value::Bool(false)
    );
    assert_eq!(
        after.policy().get("stop").unwrap()["requireSlowSuite"],
        Value::Bool(true)
    );
    h.retire(end()).unwrap();
}
