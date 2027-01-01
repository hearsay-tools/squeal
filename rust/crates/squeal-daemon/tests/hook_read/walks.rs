//! 032-571: what a peer's publication takes from a hook that has read. A tool
//! hook's news goes on when a peer listed the file under another key. All that
//! can move a key or a claim of this worktree still refuses it.
//! 032-706: a hook that read no list goes on beside any other list.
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

/// What can need the counts of coverage reads the lists (`Prepared::walks`).
#[test]
#[ignore = "requires paired Node executables"]
fn only_the_news_of_a_tool_passes_a_walk_under_another_key() {
    beside_a_peer(true);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_hook_that_read_no_walk_passes_any_other_walk_and_no_other_key() {
    beside_a_peer(false);
}

fn beside_a_peer(reads: bool) {
    let repo = Repo::live("import test from 'node:test';test('pass',()=>{});", true);
    let code = match reads {
        true => r#""complexity":{"enabled":true},"lint":{"enabled":false}"#,
        false => r#""complexity":{"enabled":false},"lint":{"enabled":false}"#,
    };
    configure(&repo, code);
    let _guard = daemon::launch::ServerGuard::acquire(&repo.scratch).unwrap();
    let (pool, _) = single_slot(&repo);
    let s = settings(&repo.root);
    let pin = write(&repo, |tx, id| {
        let facts = consumers::Facts::new(100, Harness::ClaudeCode);
        Ok(consumers::open_at_stop(tx, &consumers::Key::new(id, "s", "main")?, &facts)?.unwrap())
    });
    let h = pool.start(s.clone()).unwrap();
    let owner = Owner::bind(&repo.scratch, &h, &s, h.incarnation()).unwrap();
    wait(|| {
        h.hook_status(end()).is_ok_and(|e| {
            let settled = Some(squeal_scheduler::Phase::Settled);
            !e.refining && e.files.first().is_some_and(|f| f.phase == settled)
        })
    });
    // Facts and a peek never do.
    let rest = |read: bool| vec![true, true, read, read];
    let command = "squeal".into();
    let req = request(&pin, &command);
    let guard = |name: &str, plan| {
        req.observe(&repo.scratch, Mode::Fresh(&owner), live(), plan, |step| {
            step.recheck()?;
            Ok(step.guard)
        })
        .unwrap_or_else(|e| panic!("{name}: {e:?}"))
    };
    let all = || {
        let tool = guard("tool", Plan::News(news(Event::Tool)));
        let others = [
            guard("facts", Plan::Facts),
            guard("peek", Plan::News(news(Event::Peek))),
            guard("prompt", Plan::News(news(Event::Prompt))),
            guard("stop", Plan::Both(news(Event::Stop))),
        ];
        (tool, others)
    };
    // 032-1233: a later list that moved nothing leaves the row at its older
    // revision. The row counts as that of the list, for each plan.
    write(&repo, |tx, id| left(tx, id, -1));
    let (tool, others) = all();
    write(&repo, move |tx, id| {
        assert!(tool.revalidate(tx)?);
        for guard in &others {
            assert!(guard.revalidate(tx)?);
        }
        left(tx, id, 1)
    });
    let (tool, others) = all();
    write(&repo, move |tx, id| {
        // Each case from the same rows, as the writer compares them at the vote.
        let after = |change: &dyn Fn() -> Result<()>| -> Result<(bool, Vec<bool>)> {
            tx.execute_batch("SAVEPOINT one")?;
            change()?;
            let told = tool.revalidate(tx)?;
            let rest = (others.iter().map(|g| g.revalidate(tx))).collect::<Result<_>>()?;
            tx.execute_batch("ROLLBACK TO one; RELEASE one")?;
            Ok((told, rest))
        };
        assert_eq!(after(&|| Ok(()))?, (true, vec![true; 4]));
        let foreign = after(&|| publish(tx, id, Some("another")))?;
        assert_eq!(foreign, (true, rest(!reads)));
        let same = after(&|| publish(tx, id, None))?;
        assert_eq!(same, (!reads, rest(!reads)), "the same key");
        assert_eq!(after(&|| unkeyed(tx, id, true))?, (true, rest(!reads)));
        let other = after(&|| unkeyed(tx, id, false))?;
        assert_eq!(other, (!reads, rest(!reads)), "other text");
        let refused = (false, vec![false; 4]);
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
    let stop = guard("stop", Plan::Both(news(Event::Stop)));
    write(&repo, move |tx, id| {
        assert!(tool.revalidate(tx)? && stop.revalidate(tx)?);
        tx.execute(
            "UPDATE main.test_file_keys SET key=(SELECT key FROM test_file_keys WHERE worktree_id=?)
             WHERE worktree_id='peer'",
            [id],
        )?;
        assert_eq!((tool.revalidate(tx)?, stop.revalidate(tx)?), (true, !reads));
        tx.execute("UPDATE test_files SET closure_paths='[\"new.mjs\"]'", [])?;
        assert_eq!(
            (tool.revalidate(tx)?, stop.revalidate(tx)?),
            (!reads, !reads)
        );
        Ok(())
    });
    h.retire(end()).unwrap();
}
