use super::{results_fixture::*, *};
use rusqlite::Connection;
use squeal_engine::outcomes::Completion;
use squeal_json::{parse, to_string};

fn setup() -> (
    tempfile::TempDir,
    Scratch,
    ServerGuard,
    Connection,
    External,
) {
    let (tmp, scratch, guard) = fixture();
    let env = env(tmp.path());
    let writers = Writers::open(&scratch).unwrap();
    let ext = inputs(&scratch, &env, 50);
    writers.close().unwrap();
    let mut db = Connection::open_in_memory().unwrap();
    let schema = include_str!("../../../../../test/contracts/store/schema.sql");
    db.execute_batch(
        schema
            .split_once("-- database: store.sqlite")
            .unwrap()
            .1
            .split("-- database: ")
            .next()
            .unwrap(),
    )
    .unwrap();
    let root = env.root().to_str().unwrap();
    let tx = db.transaction().unwrap();
    let id = ledger::register(&tx, root, &format!("{root}/.git"), true, 1).unwrap();
    assert_eq!(id, ext.worktree());
    tx.execute(
        "INSERT INTO revisions VALUES(?,2,2,NULL,0,'watch','[]')",
        [&id],
    )
    .unwrap();
    tx.commit().unwrap();
    produce(&mut db, &id, "own", 10);
    (tmp, scratch, guard, db, ext)
}

fn produce(db: &mut Connection, wt: &str, run: &str, caller: i64) {
    inventory(db, wt, Some("K"));
    let raw = to_string(&report(&[("case", "fail")])).replace(
        r#""stack":null"#,
        &format!(r#""stack":"at src.js:3:9\nat x.js:{caller}:4""#),
    );
    let batch = batch(db, wt, "K", run, Completion::Report(&parse(&raw).unwrap()));
    results_fixture::apply(db, &batch);
}

fn read(db: &mut Connection, ext: &External) -> Result<Registration> {
    changed(db, ext, "")
}

fn changed(db: &mut Connection, ext: &External, sql: &str) -> Result<Registration> {
    let tx = db.transaction()?;
    tx.execute_batch(sql)?;
    let key = Key::new(ext.worktree(), "session", "main")?;
    let (facts, seed) = ext.read(&tx, &key, Harness::Codex)?;
    let opened = open(&tx, &key, &Origin::Start { source: None }, &facts)?;
    seed.save(&tx, &opened)?;
    Ok(owed(&tx, &opened.consumer)?.unwrap().seed)
}

#[test]
fn exact_run_only_even_when_peer_matches_time_fingerprint_and_throw() {
    let (_tmp, _scratch, _guard, mut db, ext) = setup();
    let seed = read(&mut db, &ext).unwrap();
    for failure in [&seed.known[0], &seed.recorded().unwrap().known[0]] {
        let facts = failure.recorded.as_ref().expect("own producing run");
        assert_eq!(facts.worktree_id, ext.worktree());
        assert_eq!(facts.revision, 1.);
        assert_eq!(facts.recorded_at, Some(25.));
        assert_eq!(facts.load_per_cpu, None);
        assert_eq!(facts.no_earlier_pass, Some(true));
        assert_eq!(failure.frame.as_ref().unwrap().line, 10.);
        assert!(!failure.recorded_unknown);
    }
    let legacy = changed(&mut db, &ext, "DELETE FROM meta WHERE key LIKE 'failure-%'").unwrap();
    let facts = legacy.known[0].recorded.as_ref().unwrap();
    assert_eq!(facts.recorded_at, Some(25.));
    assert_eq!(facts.no_earlier_pass, None);
    produce(&mut db, "peer", "replacement", 20);
    assert_eq!(history(&mut db, ext.worktree())[0].1.run.run_id, "own");
    let seed = read(&mut db, &ext).unwrap();
    for failure in [&seed.known[0], &seed.recorded().unwrap().known[0]] {
        assert!(failure.recorded.is_none() && failure.recorded_unknown && failure.frame.is_none());
    }
}

#[test]
fn an_actual_same_key_pass_suppresses_new_failure_advice() {
    let (_tmp, _scratch, _guard, mut db, ext) = setup();
    inventory(&mut db, "peer", Some("K"));
    let pass = batch(
        &mut db,
        "peer",
        "K",
        "pass",
        Completion::Report(&report(&[("case", "pass")])),
    );
    results_fixture::apply(&mut db, &pass);
    produce(&mut db, ext.worktree(), "again", 30);
    let seed = read(&mut db, &ext).unwrap();
    let f = &seed.known[0];
    assert_eq!(f.recorded.as_ref().unwrap().no_earlier_pass, None);
    assert_eq!(f.frame.as_ref().unwrap().line, 30.);
}

#[test]
fn no_lookalikes_or_partial_evidence() {
    let (_tmp, _scratch, _guard, mut db, ext) = setup();
    for sql in [
        "UPDATE results SET run_id='other'",
        "UPDATE results SET recorded_at=26",
        "UPDATE results SET worktree_id='peer'",
        "UPDATE results SET commit_sha=NULL",
        "UPDATE results SET revision=2",
        "UPDATE results SET outcome='pass'",
        "UPDATE results SET fingerprint='different'",
        "UPDATE results SET key='other'",
        "DELETE FROM results",
        "DELETE FROM meta WHERE key LIKE 'dev.results.%'",
    ] {
        let seed = changed(&mut db, &ext, sql).unwrap();
        let f = &seed.known[0];
        assert!(
            f.recorded_unknown && f.recorded.is_none() && f.frame.is_none(),
            "{sql}"
        );
    }
    for sql in [
        r#"INSERT OR REPLACE INTO meta SELECT 'failure-keys:'||id,'{"test\u0000p\u0000x.js\u0000case":"different"}' FROM worktrees"#,
        "DELETE FROM runs",
        "DELETE FROM known_states WHERE outcome='pass'",
        "UPDATE meta SET value='broken' WHERE key LIKE 'dev.results.%'",
        "UPDATE known_states SET origin_kind='inherited',origin_worktree='other'",
    ] {
        assert!(changed(&mut db, &ext, sql).is_err(), "{sql}");
    }
}

#[test]
fn rederive_missing_fingerprint_only_from_intact_failure_text() {
    let (_tmp, _scratch, _guard, mut db, ext) = setup();
    let missing = "UPDATE results SET fingerprint=NULL";
    let good = changed(&mut db, &ext, missing).unwrap();
    assert!(good.known[0].recorded.is_some() && good.known[0].frame.is_some());
    let damage = "UPDATE failure_texts SET errors=replace(errors,'x.js:10','x.js:19')";
    let seed = changed(&mut db, &ext, damage).unwrap();
    assert!(seed.known[0].recorded.is_some() && seed.known[0].frame.is_none());
    let seed = changed(&mut db, &ext, &format!("{missing};{damage}")).unwrap();
    assert!(seed.known[0].recorded_unknown && seed.known[0].frame.is_none());
}

#[test]
fn historical_key_and_placement_survive_inventory_changes() {
    use squeal_text::retry_views::{RetryFact, RetryOutcome, RetryReason};
    let (_tmp, _scratch, _guard, mut db, ext) = setup();
    inventory(&mut db, ext.worktree(), Some("other"));
    db.execute_batch(r#"INSERT INTO meta VALUES
        ('failed-run-loads','{"own":1.25}'),
        ('failed-run-remotes','{"own":{"p\u0000x.js":"runner","p\u0000y.js":"other"}}'),
        ('retries','[
          {"id":"1","key":"K","session":"s","testFile":{"project":"p","path":"x.js"},"reason":"environment","askedAt":3,"askedIn":"w","claim":null,"end":null},
          {"id":"2","key":"K","session":"s","testFile":{"project":"p","path":"x.js"},"reason":"load","askedAt":4,"askedIn":"w","claim":null,"end":null,"noResult":true}
        ]')"#).unwrap();
    for sql in ["", "UPDATE test_file_keys SET pending='queued'"] {
        let seed = changed(&mut db, &ext, sql).unwrap();
        let facts = seed.known[0].recorded.as_ref().unwrap();
        assert_eq!(facts.remote.as_ref().unwrap(), "runner");
        assert_eq!(facts.load_per_cpu, Some(1.25));
        assert_eq!(
            facts.retry,
            Some(RetryFact {
                reason: RetryReason::Environment,
                outcome: RetryOutcome::Pending
            })
        );
        assert_eq!(facts.no_earlier_pass, Some(true));
    }
}

#[test]
fn inherited_requires_both_maps_and_source_not_local_observation() {
    let (_tmp, _scratch, _guard, mut db, ext) = setup();
    db.execute_batch("DELETE FROM meta WHERE key LIKE 'dev.results.%';
        UPDATE known_states SET origin_kind='inherited',origin_worktree='peer',observed_at=7 WHERE outcome='fail'").unwrap();
    assert!(read(&mut db, &ext).unwrap().known[0].recorded_unknown);
    db.execute("UPDATE results SET worktree_id='peer'", [])
        .unwrap();
    let seed = read(&mut db, &ext).unwrap();
    let f = &seed.known[0];
    let facts = f.recorded.as_ref().unwrap();
    assert_eq!(facts.worktree_id, "peer");
    assert_eq!(facts.worktree_root, None);
    assert_eq!(facts.revision, 1.);
    assert_eq!(f.observed_at, 7.);
    let imported = changed(&mut db, &ext, "UPDATE known_states SET origin_kind=NULL,origin_worktree='import:ci' WHERE outcome='fail'; UPDATE results SET worktree_id='import:ci'").unwrap();
    assert_eq!(
        imported.known[0].recorded.as_ref().unwrap().worktree_id,
        "import:ci"
    );
    for sql in [
        "DELETE FROM meta WHERE key LIKE 'failure-keys:%'",
        "DELETE FROM meta WHERE key LIKE 'failure-producers:%'",
        "UPDATE known_states SET origin_kind=NULL,origin_worktree=NULL",
    ] {
        assert!(
            changed(&mut db, &ext, sql).unwrap().known[0].recorded_unknown,
            "{sql}"
        );
    }
}

#[path = "producer/guards.rs"]
mod guards;

#[test]
fn independent_eviction_and_unknown_do_not_reorder_the_same_key() {
    let (_tmp, _scratch, _guard, mut db, ext) = setup();
    let wt = ext.worktree();
    let names: Vec<_> = (0..1025).map(|i| format!("case{i}")).collect();
    let cases = |outcome| {
        names
            .iter()
            .map(|name| (name.as_str(), outcome))
            .collect::<Vec<_>>()
    };
    run(&mut db, wt, "K", "passes", &cases("pass"));
    let failed = cases("fail");
    run(&mut db, wt, "K", "failures", &failed);
    // The key re-enters only for the one evicted check. All producers
    // change on this repeat, but none of the flip notes should move.
    assert!(run(&mut db, wt, "K", "repeat", &failed).is_empty());
    let lost = batch(&mut db, wt, "K", "lost", Completion::Lost);
    results_fixture::apply(&mut db, &lost);
    for (key, gone, newest) in [
        (format!("failure-keys:{wt}"), 1, 0),
        (format!("failure-producers:{wt}"), 0, 1024),
        ("flaky-checks".into(), 0, 1024),
    ] {
        let raw: String = db
            .query_row("SELECT value FROM meta WHERE key=?", [&key], |r| r.get(0))
            .unwrap();
        let v = parse(&raw).unwrap();
        let map = v.as_object().unwrap();
        let id = |i| format!("test\0p\0x.js\0case{i}");
        assert_eq!(map.len(), 1024, "{key}");
        assert!(map.get(&id(gone)).is_none(), "{key}");
        let (last, value) = map.iter().last().unwrap();
        assert_eq!(last, id(newest).as_str(), "{key}");
        if key.starts_with("failure-producers:") {
            assert_eq!(value["runId"], "repeat");
        }
    }
}
