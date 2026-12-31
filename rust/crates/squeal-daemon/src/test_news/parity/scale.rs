//! What a hook after a tool reads does not grow with the worktree (032-871). In
//! a used store of 47,000 checks each whole read is 20 to 100 ms of work, and
//! a second and more where the system has the store's pages no longer in memory.
use super::*;
use crate::{results, test_news::concerned, writer::steps};
use squeal_engine::outcomes::{Check, State};

/// A worktree of so many passing checks, ten in a file, told to the agent. One
/// of them fails now, and another file has a first pass.
fn bed(checks: i64) -> (tempfile::TempDir, Scratch, Writers, Pin) {
    let (tmp, s, writers, mut db, pin, _) = fixture();
    let tx = db.transaction().unwrap();
    let many = format!(
        "WITH RECURSIVE n(i) AS (VALUES(2) UNION ALL SELECT i+1 FROM n WHERE i<{checks})
         INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
             SELECT i,'test','p',printf('f%05d.js',i/10),'case '||i,0,1 FROM n;
         INSERT INTO main.known_states(worktree_id,check_id,outcome,validity)
             SELECT 'w',id,'pass','stale' FROM checks WHERE id>1 AND id/10!=2;
         INSERT INTO main.test_file_keys
             SELECT DISTINCT 'w','p',test_path,'A',1,NULL FROM checks WHERE id>1;"
    );
    tx.execute_batch(&many).unwrap();
    tx.execute(
        "INSERT INTO runs VALUES ('run','peer',1,'[]',NULL,'logs',1,2,'completed')",
        [],
    )
    .unwrap();
    let mut known = witnesses::peer();
    known.states = (20..30)
        .map(|i| State {
            check: Check::Test(format!("case {i}").into()),
            outcome: if i == 25 {
                Outcome::Fail
            } else {
                Outcome::Pass
            },
            duration_ms: None,
            summary: None,
            location: None,
            fingerprint: (i == 25).then(|| "print".into()),
        })
        .collect();
    let ran = [(TestFileRef::new("p", "f00002.js"), known)].into();
    let (kept, _) = results::dormant::adopt(&tx, "w", &ran, 1, 1).unwrap();
    assert!(kept.is_empty());
    // The mark tells them all as passed.
    let view = pin.view(&tx).unwrap();
    assert!(view.commit_complete(&tx, &[], &[], 5).unwrap());
    tx.execute_batch(
        "INSERT INTO transitions(worktree_id,check_id,kind,from_outcome,to_outcome,to_fingerprint,revision,at)
             VALUES ('w',25,'pass-to-fail','pass','fail','print',1,9);",
    )
    .unwrap();
    tx.commit().unwrap();
    (tmp, s, writers, pin)
}

/// The steps of SQLite, in hundreds, and the births read.
fn cost(checks: i64, read: impl Fn(&Transaction<'_>, &Pin) -> Result<()>) -> (u64, usize) {
    let (_tmp, s, _writers, pin) = bed(checks);
    writer::snapshot(&s, Main, |_| Ok(())).unwrap();
    let empty = {
        steps::take();
        writer::snapshot(&s, Main, |_| Ok(())).unwrap();
        steps::take()
    };
    consumers::BIRTHS.take();
    writer::snapshot(&s, Main, |tx| read(tx, &pin)).unwrap();
    (steps::take() - empty, consumers::BIRTHS.take())
}

fn news(tx: &Transaction<'_>, pin: &Pin) -> Result<()> {
    let roots = news::TempRoots::new(&["/tmp"]);
    let owed = concerned::owed(tx, pin, 10, &roots)?;
    let doubt = match owed {
        concerned::Owed::Other(doubt) => doubt,
        concerned::Owed::Nothing => "nothing",
        concerned::Owed::Marks(_) => "marks",
        concerned::Owed::Fixes => "fixes",
        concerned::Owed::Unknown => "unknown",
    };
    assert_eq!(doubt, "news of tests");
    let told = cache::told(tx, pin, 10, None, false)?;
    assert_eq!(told.rows.states.len(), 10);
    assert_eq!(news::plan(&told.snapshot(&roots), None).entries.len(), 1);
    // As the look before the vote, and the writer.
    let guard = told.guard().clone();
    assert!(cache::digest(tx, &guard)? == guard.digest);
    Ok(())
}

#[test]
fn the_news_of_one_file_costs_the_same_in_a_large_worktree() {
    let (small, large) = (cost(200, news), cost(20_000, news));
    println!("{small:?} {large:?}");
    assert!(large.0 <= small.0 + 5, "{small:?} {large:?}");
    assert_eq!((small.1, large.1), (30, 30));
}
