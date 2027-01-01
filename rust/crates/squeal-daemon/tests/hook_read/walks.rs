//! 032-571: what a peer's publication takes from a hook that has read. A tool
//! hook's news goes on when a peer listed the file under another key. All that
//! can move a key or a claim of this worktree still refuses it.
//! 032-706: a hook that read no list goes on whatever list replaces it.
use super::*;
use rusqlite::{Result, Transaction};

/// The peer lists the file again under `key`, with one more path.
fn publish(tx: &Transaction<'_>, id: &str, key: Option<&str>) -> Result<()> {
    tx.execute(
        "INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES('peer','/peer','/git',0,1)",
        [],
    )?;
    tx.execute(
        "INSERT OR REPLACE INTO main.test_file_keys(worktree_id,project,path,key,revision,pending)
         SELECT 'peer',project,path,coalesce(?2,key),revision,NULL FROM test_file_keys WHERE worktree_id=?1",
        (id, key),
    )?;
    let changed = tx.execute(
        "UPDATE test_files SET updated_by='peer',closure_paths=json_insert(closure_paths,'$[#]','new.mjs')",
        [],
    )?;
    assert_eq!(changed, 1);
    Ok(())
}

/// The publisher loses its key before it lists the file again.
fn unkeyed(tx: &Transaction<'_>, id: &str, same: bool) -> Result<()> {
    publish(tx, id, None)?;
    if same {
        tx.execute(
            "UPDATE test_files SET closure_paths=json_remove(closure_paths,'$[#-1]')",
            [],
        )?;
    }
    let sql = "UPDATE main.test_file_keys SET key=NULL WHERE worktree_id='peer'";
    assert_eq!(tx.execute(sql, [])?, 1);
    Ok(())
}

/// Moves the row's own revision, and not the one that readers take.
fn left(tx: &Transaction<'_>, id: &str, by: i64) -> Result<()> {
    let sql = format!(
        "SELECT revision,{} FROM test_file_keys k WHERE worktree_id=?1",
        squeal_store::repos::KEY_REVISION
    );
    let read = || {
        tx.query_row(&sql, [id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })
    };
    let before = read()?;
    let sql = "UPDATE main.test_file_keys SET revision=revision+?2 WHERE worktree_id=?1";
    assert_eq!(tx.execute(sql, (id, by))?, 1);
    assert_eq!(read()?, (before.0 + by, before.1));
    Ok(())
}

/// A session that owes no start message, so a tool hook may speak.
fn at_stop(repo: &Repo) -> Pin {
    write(repo, |tx, id| {
        let facts = consumers::Facts::new(100, Harness::ClaudeCode);
        Ok(consumers::open_at_stop(tx, &consumers::Key::new(id, "s", "main")?, &facts)?.unwrap())
    })
}

/// `tool` and `decoded` read the list, the others did not.
#[test]
#[ignore = "requires paired Node executables"]
fn a_list_that_was_read_must_stay_and_any_other_may_change() {
    let repo = Repo::live("import test from 'node:test';test('pass',()=>{});", true);
    configure(
        &repo,
        r#""complexity":{"enabled":false},"lint":{"enabled":false}"#,
    );
    let _guard = daemon::launch::ServerGuard::acquire(&repo.scratch).unwrap();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let pin = at_stop(&repo);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| {
        h.hook_status(end()).is_ok_and(|e| {
            let settled = Some(squeal_scheduler::Phase::Settled);
            e.files.first().is_some_and(|f| f.phase == settled)
        })
    });
    let command = "squeal".into();
    let req = request(&pin, &command);
    let guard = |name: &str, plan| {
        req.observe(&repo.scratch, Mode::Fresh(&owner), live(), plan, |step| {
            step.recheck()?;
            Ok(step.guard)
        })
        .unwrap_or_else(|e| panic!("{name}: {e:?}"))
    };
    // Of a peer without a key it reads the text, and has no paths.
    let decoded = |paths| {
        let cut = owner.fresh(end()).unwrap();
        cut.project(&pin, 200, None, live(), |_, i| {
            assert_eq!(i.closures[0].is_some(), paths);
            Ok(())
        })
        .unwrap()
        .1
    };
    let unedited = || News {
        edited: false,
        ..news(Event::Tool)
    };
    let all = || {
        let tool = guard("tool", Plan::News(news(Event::Tool)));
        let others = [
            guard("facts", Plan::Facts),
            guard("tool without an edit", Plan::News(unedited())),
            guard("peek", Plan::News(news(Event::Peek))),
            guard("prompt", Plan::News(news(Event::Prompt))),
            guard("stop", Plan::Both(news(Event::Stop))),
        ];
        (tool, decoded(true), others)
    };
    // 032-1233: a later list that moved nothing leaves the row at its older
    // revision. The row counts as that of the list, for each plan.
    write(&repo, |tx, id| left(tx, id, -1));
    let (tool, read, others) = all();
    write(&repo, move |tx, id| {
        assert!(tool.revalidate(tx)? && read.revalidate(tx)?);
        for guard in &others {
            assert!(guard.revalidate(tx)?);
        }
        left(tx, id, 1)
    });
    let (tool, read, others) = all();
    write(&repo, move |tx, id| {
        // Each case from the same rows, as the writer compares them at the vote.
        let after = |change: &dyn Fn() -> Result<()>| -> Result<(bool, bool, Vec<bool>)> {
            tx.execute_batch("SAVEPOINT one")?;
            change()?;
            let (told, read) = (tool.revalidate(tx)?, read.revalidate(tx)?);
            let rest = (others.iter().map(|g| g.revalidate(tx))).collect::<Result<_>>()?;
            tx.execute_batch("ROLLBACK TO one; RELEASE one")?;
            Ok((told, read, rest))
        };
        assert_eq!(after(&|| Ok(()))?, (true, true, vec![true; 5]));
        let rest = vec![true; 5];
        let foreign = after(&|| publish(tx, id, Some("another")))?;
        assert_eq!(foreign, (true, false, rest.clone()));
        let same = after(&|| publish(tx, id, None))?;
        assert_eq!(same, (false, false, rest.clone()), "the same key");
        let gone = after(&|| unkeyed(tx, id, true))?;
        assert_eq!(gone, (true, false, rest.clone()));
        let other = after(&|| unkeyed(tx, id, false))?;
        assert_eq!(other, (false, false, rest), "other text");
        let refused = (false, false, vec![false; 5]);
        for sql in [
            "DELETE FROM test_files WHERE updated_by=?",
            "UPDATE main.test_file_keys SET key='moved' WHERE worktree_id=?",
            "UPDATE main.test_file_keys SET key=NULL WHERE worktree_id=?",
            "UPDATE main.test_file_keys SET revision=revision+1 WHERE worktree_id=?",
            "UPDATE main.test_file_keys SET pending='running' WHERE worktree_id=?",
            "INSERT OR REPLACE INTO meta(key,value) VALUES('dev.ledger.'||?||'.stamp','999999')",
        ] {
            let change = || {
                publish(tx, id, Some("another"))?;
                if sql.contains("DELETE") {
                    tx.execute("UPDATE test_files SET updated_by=?", [id])?;
                }
                assert_eq!(tx.execute(sql, [id])?, 1, "{sql}");
                Ok(())
            };
            assert_eq!(after(&change)?, refused, "{sql}");
        }
        Ok(())
    });
    // A read while the peer had no key, and the peer gets the same key back.
    write(&repo, |tx, id| unkeyed(tx, id, true));
    let tool = guard("tool", Plan::News(news(Event::Tool)));
    let (read, stop) = (decoded(false), guard("stop", Plan::Both(news(Event::Stop))));
    write(&repo, move |tx, id| {
        let now = || -> Result<_> {
            Ok((
                tool.revalidate(tx)?,
                read.revalidate(tx)?,
                stop.revalidate(tx)?,
            ))
        };
        assert_eq!(now()?, (true, true, true));
        tx.execute(
            "UPDATE main.test_file_keys SET key=(SELECT key FROM test_file_keys WHERE worktree_id=?)
             WHERE worktree_id='peer'",
            [id],
        )?;
        assert_eq!(now()?, (true, false, true));
        tx.execute("UPDATE test_files SET closure_paths='[\"new.mjs\"]'", [])?;
        assert_eq!(now()?, (false, false, true));
        Ok(())
    });
    h.retire(end()).unwrap();
}

/// What is said of a failure comes from the list of its file, also where no
/// other list is read. A peer's list of it is not said, as of any file.
#[test]
#[ignore = "requires paired Node executables"]
fn the_list_of_a_failing_file_must_stay_where_no_other_is_read() {
    let repo = Repo::live(
        "import test from 'node:test';test('red',()=>{throw Error('fail')});",
        true,
    );
    configure(
        &repo,
        r#""complexity":{"enabled":false},"lint":{"enabled":false}"#,
    );
    let _guard = daemon::launch::ServerGuard::acquire(&repo.scratch).unwrap();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let pin = at_stop(&repo);
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    failed(&h);
    let command = "squeal".into();
    let req = request(&pin, &command);
    let plan = Plan::News(News {
        edited: false,
        ..news(Event::Tool)
    });
    let tool = req
        .observe(&repo.scratch, Mode::Fresh(&owner), live(), plan, |step| {
            step.recheck()?;
            Ok(step.guard)
        })
        .unwrap();
    write(&repo, move |tx, id| {
        assert!(tool.revalidate(tx)?);
        let listed = "UPDATE test_files SET closure_paths=json_insert(closure_paths,'$[#]','new.mjs') WHERE updated_by=?";
        tx.execute_batch("SAVEPOINT one")?;
        assert_eq!(tx.execute(listed, [id])?, 1);
        assert!(!tool.revalidate(tx)?);
        tx.execute_batch("ROLLBACK TO one; RELEASE one")?;
        publish(tx, id, Some("another"))?;
        assert!(tool.revalidate(tx)?);
        Ok(())
    });
    h.retire(end()).unwrap();
}
