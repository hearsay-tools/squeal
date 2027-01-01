use super::*;
use crate::{inventory::witness::REHASHES, results, writer::Effect};
use squeal_engine::outcomes::{Check, Known, Provenance, State};

pub(super) fn peer() -> Known {
    Known {
        run: Provenance {
            worktree: "peer".into(),
            run_id: "run".into(),
            revision: 1,
            commit: None,
            dirty: false,
        },
        recorded_at: 5,
        seen_at: None,
        key: Some("A".into()),
        remote: None,
        states: [Check::File, Check::Test("case".into())]
            .into_iter()
            .map(|check| State {
                check,
                outcome: Outcome::Pass,
                duration_ms: Some(5.),
                summary: None,
                location: None,
                fingerprint: None,
            })
            .collect(),
    }
}

fn history(db: &mut Connection) {
    let tx = db.transaction().unwrap();
    tx.execute_batch(
        "DELETE FROM main.known_states;
        INSERT INTO main.test_file_keys VALUES ('w','p','a.js','A',1,NULL);
        INSERT INTO runs VALUES ('run','peer',1,'[]',NULL,'logs',1,2,'completed');",
    )
    .unwrap();
    let known = peer();
    let files = ["a.js", "x.js"].map(|p| (TestFileRef::new("p", p), known.clone()));
    assert!(
        results::dormant::adopt(&tx, "w", &files.into(), 1, 1)
            .unwrap()
            .0
            .is_empty()
    );
    tx.commit().unwrap();
}

#[test]
fn only_dirty_witnesses_are_rechecked_until_lineage_breaks() {
    let (_tmp, s, writers, mut db, pin, _) = fixture();
    history(&mut db);
    let check = |expected| {
        writer::snapshot(&s, Main, |tx| {
            REHASHES.take();
            evidence::LOADS.take();
            let warm = read(tx, &pin, 6, None)?;
            assert_eq!(REHASHES.take(), expected);
            assert_eq!(evidence::LOADS.take(), usize::from(expected != 0));
            let (_, cold) = cache::scan(tx, &pin, None)?;
            assert_eq!(REHASHES.take(), 2);
            assert!(warm.guard().same_digest(&cold.guard));
            assert_eq!(warm.guard().digest, proof::digest(tx, &pin, None, false)?);
            Ok(())
        })
        .unwrap()
    };
    let submit = |job| {
        writers
            .writer(Main)
            .submit(job)
            .unwrap()
            .wait_until(Instant::now() + Duration::from_secs(5))
    };
    check(2);
    let settle = Job::new("w", Priority::Edit, |tx| {
        tx.execute(
            "INSERT INTO consumer_views VALUES ('w','a','main',1,'pass',NULL,2)",
            [],
        )?;
        Ok(())
    })
    .settlement();
    assert!(matches!(submit(settle), Completion::Committed(())));
    check(0);
    let edit = Job::journal("w", Priority::Ledger, |tx, _| {
        let dirty = vec![TestFileRef::new("p", "a.js")];
        results::invalidate_files(tx, "w", &dirty)?;
        Ok((
            (),
            Effect::Files {
                dirty,
                inventory: None,
            },
        ))
    });
    assert!(matches!(submit(edit), Completion::Committed(())));
    check(1);
    let arbitrary = Job::new("peer", Priority::Edit, |tx| {
        tx.execute(
            "UPDATE main.test_file_keys SET key='new' WHERE path='x.js'",
            [],
        )?;
        Ok(())
    });
    assert!(matches!(submit(arbitrary), Completion::Committed(())));
    check(2);
    db.execute("UPDATE main.test_file_keys SET key='peer'", [])
        .unwrap();
    check(2);
    let fail = Job::journal("w", Priority::Edit, |tx, _| {
        tx.execute("UPDATE main.test_file_keys SET key=NULL", [])?;
        Err(Error::InvalidQuery)
    });
    assert!(matches!(submit(fail), Completion::RolledBack { .. }));
    check(2);
}

/// 032-668: a read beside many known failures compiled up to five questions
/// for each of them.
#[test]
fn many_failures_share_their_compiled_questions() {
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    static COMPILED: AtomicUsize = AtomicUsize::new(0);
    let compiled = |failures: usize| {
        let (_tmp, _s, _writers, mut db, pin, _) = fixture();
        db.execute_batch(
            "DELETE FROM main.known_states;
            INSERT INTO runs VALUES ('run','peer',1,'[]',NULL,'logs',1,2,'completed');",
        )
        .unwrap();
        let mut known = peer();
        known.states = (0..failures)
            .map(|i| State {
                check: Check::Test(format!("case {i}").into()),
                outcome: Outcome::Fail,
                duration_ms: Some(5.),
                summary: Some("broken".into()),
                location: None,
                fingerprint: Some("print".into()),
            })
            .collect();
        let tx = db.transaction().unwrap();
        let files = [(TestFileRef::new("p", "x.js"), known)];
        let (missing, _) = results::dormant::adopt(&tx, "w", &files.into(), 1, 1).unwrap();
        assert!(missing.is_empty());
        tx.commit().unwrap();
        COMPILED.store(0, Relaxed);
        db.authorizer(Some(|c: AuthContext<'_>| {
            COMPILED.fetch_add(usize::from(c.action == AuthAction::Select), Relaxed);
            Authorization::Allow
        }))
        .unwrap();
        let tx = db.transaction().unwrap();
        let (_, read) = cache::scan(&tx, &pin, None).unwrap();
        let failed = |s: &&news::State| s.evidence.before.is_some();
        assert_eq!(read.states.iter().filter(failed).count(), failures);
        COMPILED.load(Relaxed)
    };
    assert_eq!(compiled(40), compiled(2));
}
