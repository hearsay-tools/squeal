use super::{count, fixture::*, text};
use crate::engine::Repo;
use squeal_store::layout::worktree_id_of_real_path;

pub(super) fn legacy() -> (Repo, String) {
    let repo = Repo::new();
    let wt = worktree_id_of_real_path(repo.root.to_str().unwrap());
    let mut db = repo.fault_db();
    inventory(&mut db, &wt, Some("A"));
    run(
        &mut db,
        &wt,
        "A",
        "ts",
        &[("green", "pass"), ("red", "fail"), ("todo", "skip")],
    );
    db.execute("DELETE FROM meta WHERE key LIKE 'dev.%'", [])
        .unwrap();
    (repo, wt)
}

#[test]
fn first_registration_adopts_the_whole_ts_file() {
    let (repo, wt) = legacy();
    let mut db = repo.fault_db();
    db.execute_batch(
        r#"INSERT INTO meta VALUES ('failed-run-remotes','{"ts":{"p\u0000x.js":"runner"}}');"#,
    )
    .unwrap();
    assert!(history(&mut db, &wt).is_empty());
    let journal = repo.start("first");
    inventory(&mut db, &wt, Some("A"));
    let known = history(&mut db, &wt);
    assert_eq!(known.len(), 1);
    assert_eq!(known[0].1.run.run_id, "ts");
    assert_eq!(known[0].1.remote.as_deref(), Some("runner"));
    assert_eq!(known[0].1.states.len(), 4);
    let failure = known[0]
        .1
        .states
        .iter()
        .find(|s| s.summary.is_some())
        .unwrap();
    assert_eq!(failure.summary.as_ref().unwrap().as_str(), Some("oops"));
    assert_eq!(
        failure.fingerprint.as_ref().unwrap().as_str(),
        Some("Error: oops @ src.js:3:9")
    );
    assert_eq!(
        count(
            &db,
            "SELECT count(*) FROM known_states WHERE validity='current'"
        ),
        4
    );
    assert_eq!(
        text(
            &db,
            "SELECT location_path FROM known_states WHERE outcome='fail'"
        ),
        "src.js"
    );
    journal.retire().unwrap();
}

#[test]
fn a_stamp_or_any_local_witness_even_an_orphan_forbids_repair() {
    for key in ["dev.ledger.WT.stamp", r#"dev.results.["WT","p","other"]"#] {
        let (repo, wt) = legacy();
        let mut db = repo.fault_db();
        db.execute(
            "INSERT INTO meta VALUES (?, 'broken')",
            [key.replace("WT", &wt)],
        )
        .unwrap();
        let journal = repo.start("restart");
        assert!(history(&mut db, &wt).is_empty());
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM meta WHERE key LIKE 'dev.%' AND value='broken'"
            ),
            1
        );
        journal.retire().unwrap();
    }
}

#[test]
fn inherited_uses_producers_revision_not_local_observation() {
    let (repo, wt) = legacy();
    let mut db = repo.fault_db();
    db.execute_batch(
        r#"UPDATE runs SET worktree_id='peer';
           UPDATE results SET worktree_id='peer';
           UPDATE main.known_states SET origin_kind='inherited',origin_worktree='peer',
               origin_commit=commit_sha,observed_at=0;
           INSERT INTO meta VALUES ('dev.ledger.peer.stamp','other'),
               ('dev.results.["peer","p","x.js"]','other');"#,
    )
    .unwrap();
    let journal = repo.start("linked");
    let known = history(&mut db, &wt);
    assert_eq!(known.len(), 1);
    assert_eq!(known[0].1.run.worktree, "peer");
    assert_eq!(known[0].1.run.revision, 1);
    assert_eq!(known[0].1.run.run_id, "ts");
    journal.retire().unwrap();
}

#[test]
fn an_incomplete_or_contradictory_set_never_gets_a_witness() {
    let damages = [
        "UPDATE main.test_file_keys SET key=''",
        "UPDATE main.test_file_keys SET key=NULL",
        "DELETE FROM main.known_states",
        "DELETE FROM results WHERE outcome='fail'",
        "DELETE FROM main.known_states WHERE outcome='fail'",
        "UPDATE main.known_states SET validity='stale' WHERE outcome='skip'",
        "UPDATE main.known_states SET pending_phase='queued' WHERE outcome='skip'",
        "UPDATE main.known_states SET outcome='unknown' WHERE outcome='skip'; UPDATE results SET outcome='unknown' WHERE outcome='skip'",
        "UPDATE main.known_states SET outcome='pass' WHERE outcome='skip'",
        "UPDATE main.known_states SET duration_ms=0 WHERE outcome='fail'",
        "UPDATE main.known_states SET location_line=4 WHERE outcome='fail'",
        "UPDATE results SET location_column=3 WHERE outcome='skip'",
        "UPDATE main.known_states SET summary='other' WHERE outcome='fail'",
        "UPDATE main.known_states SET fingerprint=NULL WHERE outcome='fail'",
        "UPDATE meta SET value=replace(value,'ts','other') WHERE key LIKE 'failure-producers:%'",
        "UPDATE meta SET value=replace(value,'A','B') WHERE key LIKE 'failure-keys:%'",
        "DELETE FROM failure_texts",
        "UPDATE failure_texts SET errors='[]'",
        "UPDATE main.known_states SET observed_at=7",
        "UPDATE main.known_states SET origin_commit='bogus'",
        "UPDATE main.known_states SET origin_worktree='other'",
        "UPDATE main.known_states SET origin_kind='inherited'",
        "UPDATE main.known_states SET origin_kind=NULL,origin_worktree='import:x'",
        "UPDATE results SET dirty=0 WHERE outcome='fail'",
        "UPDATE results SET recorded_at=24 WHERE outcome='skip'",
        "UPDATE results SET commit_sha=NULL WHERE outcome='skip'",
        "UPDATE results SET worktree_id='other' WHERE outcome='fail'",
        "UPDATE runs SET worktree_id='other'",
        "UPDATE runs SET revision=7",
        "UPDATE runs SET end_state=NULL",
        "UPDATE runs SET end_state='bogus'",
        "UPDATE runs SET test_files='[]'",
        "DELETE FROM runs",
        "INSERT INTO runs SELECT 'second',worktree_id,revision,test_files,checkpoint_id,log_dir,started_at,ended_at,end_state FROM runs;
        UPDATE results SET run_id='second' WHERE outcome='skip'",
    ];
    for damage in damages {
        let (repo, wt) = legacy();
        let mut db = repo.fault_db();
        db.execute_batch(damage).unwrap();
        let journal = repo.start("bad");
        assert!(history(&mut db, &wt).is_empty(), "{damage}");
        assert_eq!(
            count(
                &db,
                "SELECT count(*) FROM meta WHERE key LIKE 'dev.results.%'"
            ),
            0,
            "{damage}"
        );
        journal.retire().unwrap();
    }
}

#[test]
fn corrupt_file_in_the_same_tier_does_not_block_a_good_file() {
    let (repo, wt) = legacy();
    let mut db = repo.fault_db();
    db.execute_batch(
        r#"UPDATE runs SET test_files='[{"project":"p","path":"bad"},{"project":"p","path":"x.js"}]';
           INSERT INTO main.test_file_keys SELECT worktree_id,project,'bad','B',revision,NULL FROM test_file_keys;
           INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
               VALUES (100,'file','p','bad','',0,1);
           INSERT INTO results SELECT 100,'B','pass',1,NULL,NULL,NULL,NULL,NULL,worktree_id,
               revision,commit_sha,dirty,run_id,recorded_at,last_used_at FROM results LIMIT 1;
           INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,observed_at,commit_sha,origin_kind,duration_ms)
               SELECT worktree_id,100,'pass','current',revision,commit_sha,'own',2 FROM results LIMIT 1;"#,
    ).unwrap();
    let journal = repo.start("mixed");
    let known = history(&mut db, &wt);
    assert_eq!(known.len(), 1);
    assert_eq!(known[0].0, file());
    journal.retire().unwrap();
}
