use super::*;

/// Each writes rows of its consumer alone. What is kept equals a cold read
/// after every one, so the next turn need not read all results (032-706).
#[test]
fn no_action_of_a_turn_reads_the_results_again() {
    let mut case = Case::new();
    let mut guards = case.check(2, None);
    for action in [
        Action::Seen(2),
        Action::RecordWait,
        Action::CountHold { holds: 0 },
        Action::Seen(3),
        Action::Resume, // in turn, holds unchanged
        Action::Leaving(Some(4)),
        Action::Seen(5),
        Action::Resume, // clears leaving
        Action::End {
            idle: Default::default(),
            at_revision: None,
        },
        Action::Seen(6),
        Action::Resume, // takes idle and rotates
        Action::ResetPrompt,
        Action::Prompt,
    ] {
        case.action(action);
        guards = case.check(0, Some(&guards));
    }
}

#[test]
fn quiet_resume_checks_the_caller_and_cannot_hide_an_external_result_change() {
    let mut case = Case::new();
    let guards = case.check(2, None);
    assert!(matches!(
        case.book
            .immediate(&case.pin, &case.a, Action::Resume, deadline(), |_| Ok(
                false
            )),
        Err(crate::settlement::Error::Stale)
    ));
    let turn = case.a.turn_stamp(&case.db.transaction().unwrap()).unwrap();
    let resume = || {
        let lease = case.book.reserve(&case.pin, deadline()).unwrap();
        let same = case
            .book
            .immediate_reserved(lease, &case.a, Action::Resume, deadline(), |_| Ok(true))
            .unwrap();
        assert_eq!(same.turn(), case.pin.turn());
    };
    resume();
    writer::snapshot(&case.scratch, Main, |tx| {
        assert!(turn.current(tx)?);
        assert!(guards.iter().all(|g| g.unchanged(tx)));
        Ok(())
    })
    .unwrap();
    case.db
        .execute(
            "UPDATE main.known_states SET outcome='fail' WHERE worktree_id=? AND check_id=1",
            [case.book.worktree()],
        )
        .unwrap();
    resume();
    let after = case.check(2, Some(&guards));
    for (prior, next) in guards.iter().zip(after) {
        assert!(!prior.same_digest(&next));
    }
}

#[test]
fn resume_rewrites_noncanonical_turns_and_refuses_unpaired_stamps() {
    let mut case = Case::new();
    let set = |case: &Case, key: &str, value: &str| {
        case.db
            .execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
                (format!("{key}:{}", case.book.worktree()), value),
            )
            .unwrap();
    };
    set(
        &case,
        "turn",
        r#"{"a\nmain":{"turn":"in-turn","stopHolds":-1}}"#,
    );
    case.action(Action::Resume);
    assert_eq!(
        case.a
            .read(&case.db.transaction().unwrap(), consumers::Slot::Turn)
            .unwrap()
            .stored(),
        Some(&squeal_json::object! {"turn"=>"in-turn"})
    );
    for key in ["dev.consumer-handoff", "dev.consumer-leave", "leaving"] {
        set(&case, key, r#"{"a\nmain":{"at":3}}"#);
        assert!(
            matches!(
                case.book
                    .immediate(&case.pin, &case.a, Action::Resume, deadline(), |_| Ok(true)),
                Err(crate::settlement::Error::RolledBack)
            ),
            "{key}"
        );
        set(&case, key, "{}");
    }
}

#[test]
fn real_bundle_view_mark_contact_then_rekey_pruning() {
    let mut case = Case::new();
    let guards = case.check(2, None);
    let mut bundle = Bundle::new(&case.a)
        .heard(&case.db.transaction().unwrap(), false)
        .unwrap();
    bundle.tests = Some(Tests {
        view: case.a.view(&case.db.transaction().unwrap()).unwrap(),
        updates: [(1, Outcome::Pass), (2, Outcome::Fail), (3, Outcome::Fail)]
            .map(|(id, outcome)| {
                (
                    id,
                    Some(Entry {
                        outcome,
                        fingerprint: None,
                        told_at: 3,
                    }),
                )
            })
            .into(),
        advance: Some(3),
    });
    case.settle(bundle);
    let guards = case.check(0, Some(&guards));
    let mut edits = Bundle::new(&case.a);
    edits.patches.push(
        case.a
            .patch(
                &case.db.transaction().unwrap(),
                consumers::Change::Edits {
                    since: 2,
                    said: false,
                },
            )
            .unwrap(),
    );
    case.settle(edits);
    assert!(
        !case
            .db
            .prepare("SELECT 1 FROM meta WHERE key='rekeyed.'||?")
            .unwrap()
            .exists([case.book.worktree()])
            .unwrap()
    );
    case.check(0, Some(&guards));
}

#[test]
fn a_bundle_that_resumes_from_idle_leaves_the_base() {
    let mut case = Case::new();
    case.action(Action::End {
        idle: Default::default(),
        at_revision: None,
    });
    // The end of the turn let go of it, and the next hook reads it again.
    let guards = case.check(2, None);
    let bundle = Bundle::new(&case.a)
        .heard_at_stop(&case.db.transaction().unwrap(), false)
        .unwrap();
    case.settle(bundle);
    assert!(
        case.a
            .turn(&case.db.transaction().unwrap())
            .unwrap()
            .idle
            .is_none()
    );
    case.check(0, Some(&guards));
}

#[test]
fn peer_witness_heals_only_at_its_original_key_between_contacts() {
    use crate::{results, writer::Effect};
    let mut case = Case::new();
    let wt = case.book.worktree().to_owned();
    let tx = case.db.transaction().unwrap();
    tx.execute_batch("INSERT INTO runs VALUES ('run','peer',1,'[]',NULL,'logs',1,2,'completed');")
        .unwrap();
    tx.execute(
        "DELETE FROM main.known_states WHERE worktree_id=? AND check_id=1",
        [&wt],
    )
    .unwrap();
    let file = TestFileRef::new("p", "x.js");
    assert!(
        results::dormant::adopt(&tx, &wt, &[(file.clone(), witnesses::peer())].into(), 1, 1)
            .unwrap()
            .0
            .is_empty()
    );
    tx.commit().unwrap();
    let mut guards = case.check(2, None);
    for key in [None, Some("rekeyed"), Some("A")] {
        let root = wt.clone();
        let dirty = vec![file.clone()];
        let change = Job::journal(wt.clone(), Priority::Ledger, move |tx, _| {
            if let Some(key) = key {
                tx.execute(
                    "UPDATE main.test_file_keys SET key=? WHERE worktree_id=? AND path='x.js'",
                    [key, &root],
                )?;
                results::reclassify_files(tx, &root, &[], &dirty)?;
            } else {
                results::invalidate_files(tx, &root, &dirty)?;
            }
            Ok((
                (),
                Effect::Files {
                    dirty: dirty.clone(),
                    inventory: None,
                },
            ))
        });
        let result = case
            .writers
            .writer(Main)
            .submit(change)
            .unwrap()
            .wait_until(deadline());
        assert!(matches!(result, Completion::Committed(())), "{result:?}");
        let current: bool = case
            .db
            .query_row(
                "SELECT validity='current' FROM known_states WHERE worktree_id=? AND check_id=1",
                [&wt],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(current, key == Some("A"));
        guards = case.check(1, Some(&guards));
        case.action(Action::Seen(6));
        guards = case.check(0, Some(&guards));
    }
}

#[test]
fn view_added_to_cached_rows_cannot_exceed_the_cold_byte_budget() {
    let mut case = Case::new();
    case.db
        .execute(
            "UPDATE main.known_states SET summary=printf('%*s', 133600000, 'x')
         WHERE worktree_id=? AND check_id=1",
            [case.book.worktree()],
        )
        .unwrap();
    let guard = snapshot(&case.scratch, &case.a).guard().clone();
    let mut bundle = Bundle::new(&case.a);
    bundle.tests = Some(Tests {
        view: case.a.view(&case.db.transaction().unwrap()).unwrap(),
        updates: vec![(
            3,
            Some(Entry {
                outcome: Outcome::Fail,
                fingerprint: Some("x".repeat(700_000)),
                told_at: 4,
            }),
        )],
        advance: None,
    });
    case.settle(bundle);
    writer::snapshot(&case.scratch, Main, |tx| {
        assert!(matches!(
            read(tx, &case.a, 5, None),
            Err(Error::InvalidQuery)
        ));
        assert!(matches!(
            cache::scan(tx, &case.a, None),
            Err(Error::InvalidQuery)
        ));
        assert_eq!(
            proof::digest(tx, &case.a, None, false),
            Err(Error::InvalidQuery)
        );
        assert_eq!(guard.revalidate(tx), Err(Error::InvalidQuery));
        let peer = read(tx, &case.b, 5, None)?;
        assert_eq!(
            peer.guard().digest,
            proof::digest(tx, &case.b, None, false)?
        );
        assert_eq!(writer::epoch(tx).unwrap().refetched(), 0);
        Ok(())
    })
    .unwrap();
}

/// It removes rows of its consumer alone, so the next start uses what this one
/// read (032-1018).
#[test]
fn accepted_registration_cleanup_leaves_the_base() {
    let mut case = Case::new();
    let guards = case.check(2, None);
    let clear = case
        .a
        .read(
            &case.db.transaction().unwrap(),
            consumers::Slot::RegistrationOwed,
        )
        .unwrap()
        .clear();
    let bundle = Bundle::new(&case.a)
        .registration(clear, |tx, _| {
            tx.execute("INSERT INTO meta VALUES('forgotten','yes')", [])?;
            Ok(())
        })
        .unwrap();
    let lease = case.book.reserve(&case.pin, deadline()).unwrap();
    let report = case.book.offer(lease, bundle).unwrap();
    case.book
        .verdict(&case.pin, &report, true, 5, deadline())
        .unwrap()
        .unwrap();
    case.check(0, Some(&guards));
}
