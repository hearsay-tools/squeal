//! The live comparison is only meaningful with both proofs from one real Cut.
use squeal_daemon::{self as daemon, consumers::*, context::*, hook_read::Owner, writer::*};
use squeal_hooks::{Harness, Origin, header::Rest};
use squeal_presence::DaemonView;
use squeal_text::detail::checks::Validity;
#[path = "../registration/fixture.rs"]
#[allow(dead_code)]
mod fixture;
use fixture::*;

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
    assert!(seed.known[0].recorded.is_some());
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
