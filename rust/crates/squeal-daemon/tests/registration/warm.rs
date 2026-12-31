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

/// By the human's decision of 2026-10-09 (001-170) a failure of another
/// worktree is run here before it counts. Row 032-318 took it over (032-651).
#[test]
#[ignore = "requires paired Node executables"]
fn unchanged_sibling_inherits_a_pass_and_runs_a_failure() {
    // The start runs what is missing, or only looks up, which is the default.
    for lookup_only in [false, true] {
        unchanged_sibling(lookup_only);
    }
}

fn unchanged_sibling(lookup_only: bool) {
    let repo = Repo::live(FAIL, true);
    let peer = repo.linked();
    for root in [&repo.root, &peer] {
        fs::write(root.join("y.test.mjs"), PASS).unwrap();
    }
    let (pool, _) = single_slot(&repo);
    let root = pool.start(settings(&repo.root)).unwrap();
    settled(&root, 2);
    if lookup_only {
        let config = peer.join("squeal.config.json");
        let text = fs::read_to_string(&config).unwrap();
        let other = text.replace("lookup-then-run-missing", "lookup-only");
        assert_ne!(text, other);
        fs::write(config, other).unwrap();
    }
    let sibling = pool.start(settings(&peer)).unwrap();
    settled(&sibling, 2);
    assert_eq!(runs(&repo, &peer), 1);
    let load = |root: &Path| repo.read(|tx| squeal_daemon::results::load(tx, &id(root)));
    let (first, saved) = (load(&repo.root), load(&peer));
    let producers = |rows: &[(_, squeal_engine::outcomes::Known)]| {
        let of = |k: &squeal_engine::outcomes::Known| k.run.worktree.clone();
        rows.iter().map(|(_, k)| of(k)).collect::<Vec<_>>()
    };
    assert_eq!(producers(&saved), [id(&peer), id(&repo.root)]);
    assert_eq!(saved[0].1.key, first[0].1.key);
    assert_eq!(saved[1], first[1]);
    let origins: Vec<(String, Option<String>)> = repo.read(|tx| {
        tx.prepare(
            "SELECT origin_kind,origin_worktree FROM known_states s JOIN checks c
             ON s.check_id=c.id WHERE s.worktree_id=? AND c.kind='file'
             AND validity='current' ORDER BY c.test_path",
        )?
        .query_map([id(&peer)], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
    });
    let inherited = ("inherited".into(), Some(id(&repo.root)));
    assert_eq!(origins, [("own".into(), None), inherited]);
    // Confirmed by its own run, so no later start runs it again.
    let failures = |root: &Path| -> String {
        repo.read(|tx| {
            tx.query_row(
                "SELECT value FROM meta WHERE key=?",
                [format!("failure-keys:{}", id(root))],
                |r| r.get(0),
            )
        })
    };
    assert_eq!(failures(&repo.root), failures(&peer));
    assert!(!sibling.retire(end()).unwrap().failed);
    let restarted = pool.start(settings(&peer)).unwrap();
    settled(&restarted, 2);
    assert_eq!(runs(&repo, &peer), 1);
    assert_eq!(load(&peer), saved);
    fs::remove_file(peer.join("x.test.mjs")).unwrap();
    let remaining = restarted.evidence(end()).unwrap();
    assert_eq!(remaining.files.len(), 1);
    assert_eq!(remaining.files[0].path, "y.test.mjs");
    assert!(remaining.files[0].current);
    assert_eq!(load(&peer), saved[1..]);
    assert_eq!(runs(&repo, &peer), 1);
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
            // The other worktree's failure, confirmed here (001-170).
            assert_eq!(runs(&repo, &peer), 1);
            edit();
            wait(|| runs(&repo, &peer) > 1);
        }
        settled(&sibling, 2);
        let selected: Vec<String> = repo.read(|tx| {
            tx.prepare(
                "SELECT group_concat(value->>'path') FROM runs,json_each(test_files)
                 WHERE worktree_id=? GROUP BY runs.id",
            )?
            .query_map([id(&peer)], |r| r.get(0))?
            .collect()
        });
        assert_eq!(
            selected,
            vec!["x.test.mjs"; if before_join { 1 } else { 2 }]
        );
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

/// 032-777. Its results are of other keys, so they prove nothing here.
#[test]
#[ignore = "requires paired Node executables"]
fn a_new_worktree_runs_in_the_order_of_the_other_ones_times() {
    let repo = Repo::live(PASS, true);
    let peer = repo.linked();
    let files = ["w.test.mjs", "x.test.mjs", "y.test.mjs"];
    for f in files {
        fs::write(repo.root.join(f), PASS).unwrap();
        fs::write(peer.join(f), format!("{PASS}// {f}")).unwrap();
    }
    let (pool, _) = single_slot(&repo);
    let root = pool.start(settings(&repo.root)).unwrap();
    settled(&root, 3);
    // Too long to run beside another one.
    for (f, kind, ms) in [
        ("w.test.mjs", "file", 40_000),
        ("x.test.mjs", "test", 60_000),
        ("y.test.mjs", "file", 2_000),
    ] {
        repo.fault_db()
            .execute(
                "UPDATE results SET duration_ms=?1 WHERE check_id IN
                 (SELECT id FROM checks WHERE test_path=?2 AND kind=?3)",
                (ms, f, kind),
            )
            .unwrap();
    }
    let sibling = pool.start(settings(&peer)).unwrap();
    settled(&sibling, 3);
    let ran: Vec<String> = repo.read(|tx| {
        tx.prepare(
            "SELECT json_array_length(test_files)||' '||json_extract(test_files,'$[0].path')
             FROM runs WHERE worktree_id=? ORDER BY started_at,rowid",
        )?
        .query_map([id(&peer)], |r| r.get(0))?
        .collect()
    });
    assert_eq!(ran, ["1 y.test.mjs", "1 w.test.mjs", "1 x.test.mjs"]);
    assert!(!sibling.retire(end()).unwrap().failed);
    assert!(!root.retire(end()).unwrap().failed);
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
        "UPDATE main.known_states SET worktree_id='hidden' WHERE worktree_id=?",
        [id(&peer)],
    )
    .unwrap();
    // Of another worktree only a pass is a hit (001-170).
    let mut candidate = older;
    for s in &mut candidate.states {
        s.outcome = squeal_engine::outcomes::Outcome::Pass;
    }
    let mut next = repo.at(&peer, "restart");
    next.engine_mut().dormant_results(move |files| {
        assert_eq!(files.len(), 1);
        Ok([(files[0].0.clone(), candidate.clone())].into())
    });
    drive(&mut next, |j| {
        matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
    });
    assert_eq!(next.engine().pending_inherited().len(), 1);
    db.execute(
        "UPDATE main.known_states SET worktree_id=? WHERE worktree_id='hidden'",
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
        rest: None,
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
