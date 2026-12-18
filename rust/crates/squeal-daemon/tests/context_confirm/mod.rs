//! The live comparison is only meaningful with both proofs from one real Cut.
use crate::engine as fixture;
use fixture::*;
use squeal_daemon::{self as daemon, consumers::*, context::*, hook_read::Owner, writer::*};
use squeal_hooks::{Harness, Origin, header::Rest};
use squeal_presence::DaemonView;
use squeal_text::detail::checks::Validity;

fn live(at: i64) -> Presence {
    let header = DaemonView::Alive {
        last_heartbeat_at: at,
        stopping: None,
        short: None,
        late: None,
    };
    Presence {
        news: header.clone(),
        header,
        edit_down: None,
        rest: Rest::None,
        started: Some(50),
        version: Some(daemon::VERSION.into()),
        scanned: true,
    }
}

fn write<T: Send + 'static>(
    repo: &Repo,
    f: impl Fn(&rusqlite::Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
) -> T {
    let mut ticket = repo
        .writer
        .submit(Job::new("root", Priority::Edit, f))
        .unwrap();
    let mut result = None;
    wait(|| {
        result = ticket.poll();
        result.is_some()
    });
    match result.unwrap() {
        Completion::Committed(t) => t,
        Completion::RolledBack { error, .. } | Completion::Ambiguous(error) => panic!("{error}"),
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn only_the_exact_local_seed_confirms_and_an_unobserved_edit_cannot_reuse_it() {
    compare(false);
}

#[test]
#[ignore = "requires paired Node executables"]
fn changed_key_at_the_same_revision_invalidates_even_after_restoration() {
    compare(true);
}

fn compare(change_key: bool) {
    let repo = Repo::live(
        "import test from 'node:test';test('red',()=>{throw Error('fail')});",
        true,
    );
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    write(&repo, |tx| {
        tx.execute_batch(
            "WITH RECURSIVE n(i) AS (VALUES(0) UNION ALL SELECT i+1 FROM n WHERE i<1023)
            INSERT INTO meta SELECT 'failed-run-loads',json_group_object('old-'||i,0.5) FROM n;",
        )
    });
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| h.last().is_ok_and(|o| o.notifications > 0));
    let cut = owner.fresh(end()).unwrap();
    let ext = owner.external(100, None, live(100), end()).unwrap();
    let pin = write(&repo, move |tx| {
        let key = Key::new(ext.worktree(), "s", "main")?;
        let (facts, seed) = ext.read(tx, &key, Harness::Codex)?;
        let opened = open(tx, &key, &Origin::Start { source: None }, &facts)?;
        seed.save(tx, &opened)?;
        Ok(opened.consumer)
    });
    let seed = repo.read(|tx| Ok(owed(tx, &pin)?.unwrap().seed));
    let recorded = seed.recorded().unwrap();
    assert!(recorded.witnessed());
    let facts = seed.known[0].recorded.as_ref().unwrap();
    assert_eq!(facts.no_earlier_pass, Some(true));
    let load = facts.load_per_cpu.expect("tier load on Unix");
    assert!(load.is_finite() && load >= 0.);
    repo.read(|tx| {
        let (count, oldest, stored): (i64, i64, f64) = tx.query_row(
            "SELECT count(*),sum(j.key='old-0'),max(CASE WHEN j.key=r.run_id THEN j.value END)
             FROM meta m, json_each(m.value) j, results r WHERE m.key='failed-run-loads' AND r.outcome='fail'",
            [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        assert_eq!((count, oldest, stored), (1024, 0, load));
        Ok(())
    });
    assert_eq!(recorded.known[0].recorded, seed.known[0].recorded);
    assert_eq!(recorded.header["testFileCounts"]["current"], 1);
    assert_eq!(recorded.known[0].validity, Validity::Current);
    assert_eq!(recorded.origins, [Some(squeal_states::model::Origin::Own)]);
    assert_eq!(seed.known[0].validity, Validity::Stale);
    let confirm = || {
        cut.project(&pin, 200, None, live(200), |tx, i| {
            let Some(confirmed) = seed.confirm(tx, &pin, &i)? else {
                return Ok(false);
            };
            assert_eq!(confirmed.known[0].recorded, seed.known[0].recorded);
            assert_eq!(confirmed.known[0].validity, Validity::Current);
            assert_eq!(confirmed.header.counts.unwrap().current, 1.);
            assert_eq!(seed.at(), 100);
            assert_eq!(confirmed.header.daemon, seed.header.daemon);
            Ok(true)
        })
    };
    let (same, guard) = confirm().unwrap();
    assert!(same);
    // A changed key or a replaced result at this very revision cannot use
    // the same engine cut. Restore each fixture independently.
    if change_key {
        let key: String =
            repo.read(|tx| tx.query_row("SELECT key FROM test_file_keys", [], |r| r.get(0)));
        write(&repo, |tx| {
            tx.execute("UPDATE test_file_keys SET key='changed'", [])
        });
        assert!(confirm().is_err());
        write(&repo, move |tx| {
            tx.execute("UPDATE test_file_keys SET key=?", [&key])
        });
        // The states marker moved even though the key is back.
        assert!(!confirm().unwrap().0);
        // A result race on the restored key must fail the paired readers,
        // not just return a digest mismatch at the same revision.
        write(&repo, |tx| {
            tx.execute(
                "UPDATE known_states SET outcome='pass' WHERE outcome='fail'",
                [],
            )
        });
        assert!(confirm().is_err());
        h.retire(end()).unwrap();
        return;
    }
    // A linked writer can replace the result without touching this root's
    // witness. Equal key, time, commit and fingerprint do not confirm the seed.
    let original: (String, String) = repo.read(|tx| {
        tx.query_row(
            "SELECT worktree_id,run_id FROM results WHERE outcome='fail'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    });
    write(&repo, |tx| {
        tx.execute(
            "UPDATE results SET worktree_id='peer',run_id='replacement' WHERE outcome='fail'",
            [],
        )
    });
    assert!(!confirm().unwrap().0);
    let saved = repo.read(|tx| Ok(owed(tx, &pin)?.unwrap().seed));
    assert_eq!(saved.known[0].recorded, seed.known[0].recorded);
    assert_eq!(saved.known[0].validity, Validity::Stale);
    write(&repo, move |tx| {
        tx.execute(
            "UPDATE results SET worktree_id=?,run_id=? WHERE outcome='fail'",
            original.clone(),
        )
    });
    assert!(confirm().unwrap().0);
    // Same local run and states. Only the shared result lost its epoch match.
    write(&repo, |tx| {
        tx.execute(
            "UPDATE results SET recorded_at=recorded_at+1 WHERE outcome='fail'",
            [],
        )
    });
    assert!(!confirm().unwrap().0);
    let retained = repo.read(|tx| Ok(owed(tx, &pin)?.unwrap().seed));
    assert_eq!(retained.known[0].recorded, seed.known[0].recorded);
    write(&repo, |tx| {
        tx.execute(
            "UPDATE results SET recorded_at=recorded_at-1 WHERE outcome='fail'",
            [],
        )
    });
    assert!(confirm().unwrap().0);
    let old: String = repo.read(|tx| {
        tx.query_row(
            "SELECT value FROM meta WHERE key LIKE 'dev.results.%'",
            [],
            |r| r.get(0),
        )
    });
    write(&repo, |tx| {
        tx.execute(
            "UPDATE meta SET value=replace(value,'\"run\":\"','\"run\":\"retry') WHERE key LIKE 'dev.results.%'",
            [],
        )
    });
    assert!(confirm().is_err());
    write(&repo, move |tx| {
        tx.execute(
            "UPDATE meta SET value=? WHERE key LIKE 'dev.results.%'",
            [&old],
        )
    });
    assert!(confirm().unwrap().0);
    // A changed installation record can leave the rendered counts alone.
    write(&repo, |tx| {
        tx.execute(
            "INSERT INTO meta SELECT 'install-command.'||id,'\"changed\"' FROM worktrees",
            [],
        )
    });
    assert!(!confirm().unwrap().0);
    write(&repo, |tx| {
        tx.execute("DELETE FROM meta WHERE key LIKE 'install-command.%'", [])
    });
    assert!(confirm().unwrap().0);
    // Same revision, different closure. Even an unrelated owner with an
    // equal key must not authorize the original publication by substitution.
    write(&repo, |tx| {
        tx.execute("INSERT INTO test_file_keys SELECT 'peer',project,path,key,revision,pending FROM test_file_keys", [])?;
        tx.execute("UPDATE test_files SET updated_by='peer'", [])
    });
    assert!(!confirm().unwrap().0);
    write(&repo, |tx| {
        tx.execute("DELETE FROM test_file_keys WHERE worktree_id='peer'", [])?;
        tx.execute(
            "UPDATE test_files SET updated_by=(SELECT id FROM worktrees)",
            [],
        )
    });
    assert!(confirm().unwrap().0);
    std::fs::write(repo.root.join("x.test.mjs"), "// changed").unwrap();
    assert!(guard.recheck(&owner).is_err());
    assert!(confirm().is_err());
    assert!(repo.read(|tx| Ok(owed(tx, &pin)?.is_some())));
    h.retire(end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn repeated_live_and_history_views_match_an_independent_main_snapshot() {
    use daemon::test_news;
    use squeal_hooks::news;
    let repo = Repo::live(
        "import test from 'node:test';test('red',()=>{throw Error('fail')});",
        true,
    );
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| h.last().is_ok_and(|o| o.notifications > 0));
    let pin = crate::read::consumer(&repo);
    let cut = owner.fresh(end()).unwrap();
    let mut db = repo.fault_db();
    let roots = news::TempRoots::new(&["/tmp"]);
    let mut compare = |at| {
        let (_, guard) = cut
            .project(&pin, at, None, live(at), |tx, i| {
                let raw = db.transaction()?;
                let full = test_news::read(&raw, &pin, at, Some(i.evidence))?;
                let expected = i.external.status(&raw, &pin, Some(i.evidence))?;
                assert_eq!(expected.raw, i.status.raw);
                assert_eq!(expected.keys, i.status.keys);
                assert_eq!(expected.states.files, i.status.states.files);
                assert_eq!(expected.states.groups, i.status.states.groups);
                assert_eq!(
                    i.external.status(tx, &pin, None)?.raw,
                    i.external.status(&raw, &pin, None)?.raw
                );
                assert_eq!(
                    news::plan(&full.snapshot(&roots), None).patch,
                    news::plan(&i.read.snapshot(&roots), None).patch
                );
                assert!(full.guard().revalidate(tx)? && i.read.guard().revalidate(&raw)?);
                Ok(())
            })
            .unwrap();
        guard
    };
    let guard = compare(200);
    compare(300);
    let external = repo.fault_db();
    external.execute_batch("INSERT INTO test_file_keys SELECT 'peer',project,path,key,revision,pending FROM test_file_keys;
        UPDATE test_files SET updated_by='peer'; UPDATE results SET worktree_id='peer' WHERE outcome='fail';").unwrap();
    assert!(!repo.read(|tx| guard.revalidate(tx)));
    compare(400);
    external.execute_batch("UPDATE results SET worktree_id=(SELECT id FROM worktrees); DELETE FROM test_file_keys WHERE worktree_id='peer';
        UPDATE test_files SET updated_by=(SELECT id FROM worktrees);").unwrap();
    compare(500);
    external
        .execute("UPDATE runs SET log_dir='different'", [])
        .unwrap();
    assert!(
        cut.project(&pin, 600, None, live(600), |_, _| Ok(()))
            .is_err()
    );
    h.retire(end()).unwrap();
}
