use super::fixture::*;
use squeal_daemon::registration::Handle;
use squeal_store::layout::worktree_id_of_real_path;
use std::{fs, path::Path};

const PASS: &str = "import test from 'node:test';test('works',()=>{});";
const FAIL: &str = "import test from 'node:test';test('works',()=>{throw Error('red')});";

fn id(root: &Path) -> String {
    worktree_id_of_real_path(root.to_str().unwrap())
}

fn settled(h: &Handle, count: usize) {
    wait(|| {
        let files = h.status(true, end()).unwrap().detail.unwrap().files;
        files.len() == count && files.iter().all(|f| f.current)
    });
}

fn runs(repo: &Repo, root: &Path) -> i64 {
    repo.read(|tx| {
        tx.query_row(
            "SELECT count(*) FROM runs WHERE worktree_id=?",
            [id(root)],
            |r| r.get(0),
        )
    })
}

#[test]
#[ignore = "requires paired Node executables"]
fn unchanged_sibling_inherits_without_a_run() {
    let repo = Repo::live(FAIL, true);
    let peer = repo.linked();
    for root in [&repo.root, &peer] {
        fs::write(root.join("y.test.mjs"), PASS).unwrap();
    }
    let (pool, _) = single_slot(&repo);
    let root = pool.start(settings(&repo.root)).unwrap();
    settled(&root, 2);
    let sibling = pool.start(settings(&peer)).unwrap();
    settled(&sibling, 2);
    assert_eq!(runs(&repo, &peer), 0);
    let inherited: i64 = repo.read(|tx| {
        tx.query_row(
            "SELECT count(*) FROM known_states s JOIN checks c ON s.check_id=c.id
             WHERE s.worktree_id=? AND c.kind='file' AND origin_kind='inherited'
             AND origin_worktree=? AND validity='current' AND origin_commit=commit_sha",
            [id(&peer), id(&repo.root)],
            |r| r.get(0),
        )
    });
    assert_eq!(inherited, 2);
    let saved = repo.read(|tx| squeal_daemon::results::load(tx, &id(&peer)));
    assert_eq!(saved.len(), 2);
    assert_eq!(
        saved,
        repo.read(|tx| squeal_daemon::results::load(tx, &id(&repo.root)))
    );
    for key in ["failure-keys", "failure-producers"] {
        let meta = |root: &Path| -> String {
            repo.read(|tx| {
                tx.query_row(
                    "SELECT value FROM meta WHERE key=?",
                    [format!("{key}:{}", id(root))],
                    |r| r.get(0),
                )
            })
        };
        assert_eq!(meta(&repo.root), meta(&peer));
    }
    assert!(!sibling.retire(end()).unwrap().failed);
    let restarted = pool.start(settings(&peer)).unwrap();
    settled(&restarted, 2);
    assert_eq!(runs(&repo, &peer), 0);
    assert_eq!(
        repo.read(|tx| squeal_daemon::results::load(tx, &id(&peer))),
        saved
    );
    fs::remove_file(peer.join("x.test.mjs")).unwrap();
    let remaining = restarted.evidence(end()).unwrap();
    assert_eq!(remaining.files.len(), 1);
    assert_eq!(remaining.files[0].path, "y.test.mjs");
    assert!(remaining.files[0].current);
    assert_eq!(
        repo.read(|tx| squeal_daemon::results::load(tx, &id(&peer))),
        saved[1..]
    );
    assert_eq!(runs(&repo, &peer), 0);
    assert!(!restarted.retire(end()).unwrap().failed);
    assert!(!root.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn changed_key_runs_only_the_edited_file_before_and_after_join() {
    for before_join in [true, false] {
        let repo = Repo::live(FAIL, true);
        let peer = repo.linked();
        for root in [&repo.root, &peer] {
            fs::write(root.join("y.test.mjs"), PASS).unwrap();
        }
        let (pool, _) = single_slot(&repo);
        let root = pool.start(settings(&repo.root)).unwrap();
        settled(&root, 2);
        let edit = || fs::write(peer.join("x.test.mjs"), PASS).unwrap();
        if before_join {
            edit();
        }
        let sibling = pool.start(settings(&peer)).unwrap();
        if !before_join {
            settled(&sibling, 2);
            assert_eq!(runs(&repo, &peer), 0);
            edit();
            wait(|| runs(&repo, &peer) > 0);
        }
        settled(&sibling, 2);
        assert_eq!(runs(&repo, &peer), 1);
        let selected: String = repo.read(|tx| {
            tx.query_row(
                "SELECT test_files FROM runs WHERE worktree_id=?",
                [id(&peer)],
                |r| r.get(0),
            )
        });
        assert_eq!(selected, r#"[{"project":"app","path":"x.test.mjs"}]"#);
        let files = sibling.refresh(true, end()).unwrap().detail.unwrap().files;
        assert_eq!(files.len(), 2);
        for f in files {
            assert!(f.current);
            let producer = if f.file.path == "x.test.mjs" {
                &peer
            } else {
                &repo.root
            };
            assert_eq!(f.known.unwrap().run.worktree, id(producer));
        }
        let recoveries: i64 = repo.read(|tx| {
            tx.query_row(
                "SELECT count(*) FROM transitions WHERE worktree_id=? AND kind='fail-to-pass'",
                [id(&peer)],
                |r| r.get(0),
            )
        });
        assert_eq!(recoveries, i64::from(!before_join));
        assert!(!sibling.retire(end()).unwrap().failed);
        assert!(!root.retire(end()).unwrap().failed);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn unmade_runtime_input_cannot_hit_even_at_the_same_digest() {
    use squeal_store::repos::TestFileRef;
    let repo = Repo::live(PASS, false);
    let peer = repo.linked();
    let runtime = r#"{"runtimeFiles":[{"project":"app","tests":["x.test.mjs"],
        "paths":["runtime"],"createdByRun":true}],"#;
    let config = fs::read_to_string(repo.root.join("squeal.config.json"))
        .unwrap()
        .replacen('{', runtime, 1);
    for root in [&repo.root, &peer] {
        fs::write(root.join("squeal.config.json"), &config).unwrap();
    }
    fs::write(repo.root.join("runtime"), "made").unwrap();
    let (pool, _) = single_slot(&repo);
    let root = pool.start(settings(&repo.root)).unwrap();
    root.refresh(false, end()).unwrap();
    root.request(vec![TestFileRef::new("app", "x.test.mjs")], 500, end())
        .unwrap();
    settled(&root, 1);
    let saved = root.evidence(end()).unwrap();
    let sibling = pool.start(settings(&peer)).unwrap();
    let missing = sibling.evidence(end()).unwrap();
    assert_eq!(saved.files[0].key, missing.files[0].key);
    assert!(!missing.files[0].keyed && !missing.files[0].current);
    assert!(missing.files[0].known.is_none());
    assert!(
        repo.read(|tx| squeal_daemon::results::load(tx, &id(&peer)))
            .is_empty()
    );
    assert!(!sibling.retire(end()).unwrap().failed);
    assert!(!root.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn newer_own_witness_between_lookup_and_ack_wins_in_store_and_engine() {
    use journal::{commit, drive, settle};
    use squeal_engine::assembly::Write;
    let repo = Repo::live(FAIL, true);
    let peer = repo.linked();
    // Run the producer on the journal fixture's frozen clock. Preserve a
    // real candidate but break its witness. Without one a whole set of rows
    // is a hit only as a pass (032-657, `moved_on.rs`), and this is a failure.
    let mut first = repo.start("first");
    settle(&mut first);
    let older = first.engine().status().files.remove(0).known.unwrap();
    first.retire().unwrap();
    let db = repo.fault_db();
    assert_eq!(
        db.execute("DELETE FROM meta WHERE key LIKE 'dev.results.%'", [])
            .unwrap(),
        1
    );
    let pool = owners(&repo);
    let sibling = pool.start(settings(&peer)).unwrap();
    settled(&sibling, 1);
    assert_eq!(runs(&repo, &peer), 1);
    assert!(!sibling.retire(end()).unwrap().failed);
    let saved = repo.read(|tx| squeal_daemon::results::load(tx, &id(&peer)));
    let own = &saved[0].1;
    assert_eq!(own.key, older.key);
    assert!(own.recorded_at > older.recorded_at);

    // Hide the target rows only until the lookup has captured the older hit.
    // Restoring them before the inventory commit exercises the writer guard,
    // not just the normal startup filter that skips known files.
    db.execute(
        "UPDATE known_states SET worktree_id='hidden' WHERE worktree_id=?",
        [id(&peer)],
    )
    .unwrap();
    let mut next = repo.at(&peer, "restart");
    next.engine_mut().dormant_results(move |files| {
        assert_eq!(files.len(), 1);
        Ok([(files[0].0.clone(), older.clone())].into())
    });
    drive(&mut next, |j| {
        matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
    });
    assert_eq!(next.engine().pending_inherited().len(), 1);
    db.execute(
        "UPDATE known_states SET worktree_id=? WHERE worktree_id='hidden'",
        [id(&peer)],
    )
    .unwrap();
    commit(&mut next);
    assert_eq!(next.engine().status().files[0].known.as_ref(), Some(own));
    next.engine_mut().reconcile();
    settle(&mut next);
    assert_eq!(
        repo.read(|tx| squeal_daemon::results::load(tx, &id(&peer))),
        saved
    );
    assert_eq!(runs(&repo, &peer), 1);
    next.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn waiting_checkpoint_joins_a_live_tier_but_rekeys_moved_inputs() {
    use squeal_daemon::socket::Checkpoint;
    use std::time::{Duration, Instant};
    let repo = Repo::live(BLOCK, true);
    let (pool, _) = single_slot(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| h.temp().join("starts").exists());
    let query = || Checkpoint {
        files: ["x.test.mjs".into()].into(),
        wait: true,
        refresh: true,
        selection: true,
        analysis: false,
        queue: false,
    };
    // A forced discovery waits behind the blocked adapter. The comparison
    // must return a pending selection without making the test finish first.
    let joined = h.checkpoint(query(), Instant::now() + Duration::from_secs(3));
    let running = h.last().unwrap().running;
    fs::write(repo.root.join("x.test.mjs"), PASS).unwrap();
    fs::write(h.temp().join("go"), "").unwrap();
    let joined = joined.unwrap();
    assert!(running);
    assert_eq!(joined["unknown"].as_i64(), Some(1));
    assert_eq!(joined["pending"].as_bool(), Some(true));
    let moved = h.checkpoint(query(), end()).unwrap();
    assert!(moved["revision"].as_i64() > joined["revision"].as_i64());
    assert_ne!(moved["stamp"], joined["stamp"]);
    assert_eq!(moved["failed"].as_i64(), Some(0));
    settled(&h, 1);
    assert_eq!(h.checkpoint(query(), end()).unwrap()["result"], "pass");
    assert!(!h.retire(end()).unwrap().failed);
}
