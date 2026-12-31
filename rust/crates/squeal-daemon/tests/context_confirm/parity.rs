use super::*;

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
    failed(&h);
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
    external.execute_batch("INSERT INTO main.test_file_keys SELECT 'peer',project,path,key,revision,pending FROM test_file_keys;
        UPDATE test_files SET updated_by='peer'; UPDATE results SET worktree_id='peer' WHERE outcome='fail';").unwrap();
    assert!(!repo.read(|tx| guard.revalidate(tx)));
    compare(400);
    external.execute_batch("UPDATE results SET worktree_id=(SELECT id FROM worktrees); DELETE FROM main.test_file_keys WHERE worktree_id='peer';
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

#[test]
#[ignore = "requires paired Node executables"]
fn changed_inventory_matches_history_and_live_status_or_refuses_identically() {
    use daemon::test_news;
    let repo = Repo::live("import test from 'node:test';test('works',()=>{});", true);
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| {
        h.hook_status(end()).is_ok_and(|e| {
            e.files
                .first()
                .is_some_and(|f| f.phase == Some(squeal_scheduler::Phase::Settled))
        })
    });
    let pin = crate::read::consumer(&repo);
    let external = owner.external(200, None, live(200), end()).unwrap();
    let proof = h.evidence(end()).unwrap();
    assert!(proof.files[0].current);
    h.retire(end()).unwrap();
    let mut db = repo.fault_db();
    let original = repo.read(|tx| Ok(test_news::read(tx, &pin, 200, None)?.guard().clone()));
    for sql in [
        "BEGIN; UPDATE main.test_file_keys SET key='other'; ROLLBACK;",
        "INSERT INTO consumer_views SELECT worktree_id,'s','main',check_id,'pass',NULL,100 FROM known_states",
        "UPDATE main.test_file_keys SET key='other'",
        "UPDATE main.test_file_keys SET key=NULL; UPDATE main.known_states SET validity='stale'",
        "DELETE FROM main.known_states; DELETE FROM main.test_file_keys; DELETE FROM meta WHERE key LIKE 'dev.results.%'",
        "WITH RECURSIVE n(i) AS (VALUES(0) UNION ALL SELECT i+1 FROM n WHERE i<32768)
         INSERT INTO main.test_file_keys SELECT w.id,'app',printf('file-%d',i),NULL,1,NULL FROM worktrees w,n",
    ] {
        db.execute_batch(sql).unwrap();
        let raw = db.transaction().unwrap();
        for at in [300, 400] {
            repo.read(|tx| {
                let a = test_news::read(tx, &pin, at, None);
                let b = test_news::read(&raw, &pin, at, None);
                assert_eq!(a.as_ref().err(), b.as_ref().err(), "{sql}");
                assert_eq!(a.is_err(), sql.starts_with("WITH"));
                assert_eq!(original.revalidate(tx), original.revalidate(&raw));
                for basis in [None, Some(&proof)] {
                    let status = |conn| external.status(conn, &pin, basis).map(|s| (s.raw, s.keys, s.states.groups, s.states.files));
                    assert_eq!(status(tx), status(&raw), "{sql}");
                }
                Ok(())
            });
        }
    }
}
