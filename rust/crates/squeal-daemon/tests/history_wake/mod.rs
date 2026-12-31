mod fixture;
use fixture::*;
use squeal_hooks::stop::{Idle, Saved};

fn owed(key: Saved) -> Idle {
    Idle {
        owed: [("app\0x".into(), key)].into(),
        revision: Some(1),
        ..Default::default()
    }
}

fn at_k() -> Idle {
    owed(Saved::Key(Some("K".into())))
}

#[test]
fn pending_regression_survives_rejection_and_only_the_displayed_patch_lands() {
    let r = Rig::new();
    let p = r.end(at_k());
    r.quiet(&p); // A down header alone cannot wake a consumer.
    r.sql("UPDATE main.known_states SET outcome='fail', validity='pending', fingerprint='A', summary='broken A'");
    for accepted in [false, true] {
        let lease = r.book.reserve(&p, by()).unwrap();
        let delta = r.read_then(|| {
            if accepted {
                // Move both inventory and result after releasing Main, before rendering.
                r.sql("UPDATE main.test_file_keys SET key='L';
                       UPDATE main.known_states SET outcome='pass', validity='current', fingerprint=NULL, summary=NULL");
            }
        }).unwrap();
        assert_eq!(r.inspect(|tx| delta.guard.revalidate(tx)), !accepted);
        let d = delta.prepared;
        let text = d.text.unwrap();
        let s = text.as_str().unwrap();
        assert!(
            s.contains("PASS -> FAIL") && s.contains("revision 1 pending"),
            "{s}"
        );
        assert!(d.vote && d.bundle.tests.as_ref().unwrap().advance.is_none());
        let id = r.book.offer(lease, d.bundle).unwrap();
        let vote = r.book.verdict(&p, &id, accepted, 11, by()).unwrap();
        assert_eq!(vote.is_some(), accepted);
        r.inspect(|tx| {
            assert_eq!(r.consumer.turn(tx)?.idle.is_none(), accepted);
            let told = r.consumer.view(tx)?.told(1).unwrap();
            assert_eq!(told.fingerprint.as_deref(), accepted.then_some("A"));
            Ok(())
        });
        if let Some(done) = vote {
            let next = r.end_on(&done.pin, owed(Saved::Key(Some("L".into()))));
            r.accept(&next, "FAIL -> PASS");
        }
    }
    r.close();
}

const FAIL: &str = "UPDATE main.known_states SET outcome='fail',fingerprint='A',summary='broken A'";

#[test]
fn changed_fingerprint_and_recovery_at_same_key_are_historical_even_if_stored_current() {
    let r = Rig::new();
    let p = r.end(at_k());
    // A recorded failure without its proof neither wakes nor holds (032-545).
    r.unproved(FAIL);
    r.quiet(&p);
    r.sql(FAIL);
    let p = r.accept(&p, "PASS -> FAIL");
    let p = r.end_on(&p, at_k());
    r.quiet(&p);
    r.sql("UPDATE main.known_states SET fingerprint='B',summary='broken B'");
    let p = r.accept(&p, "FAIL -> FAIL");
    let p = r.end_on(&p, at_k());
    r.sql("UPDATE main.known_states SET outcome='pass',fingerprint=NULL,summary=NULL");
    r.accept(&p, "FAIL -> PASS");
    r.close();
}

#[test]
fn missing_inventory_does_not_match_saved_null_but_a_legacy_turn_needs_no_key() {
    let r = Rig::new();
    let p = r.end(owed(Saved::Key(None)));
    r.sql(FAIL);
    r.quiet(&p); // K is not null.
    r.sql("DELETE FROM main.test_file_keys");
    r.quiet(&p);
    r.sql("INSERT INTO main.test_file_keys VALUES('@wt','app','x',NULL,1,NULL)");
    let p = r.accept(&p, "PASS -> FAIL");
    let p = r.end_on(&p, owed(Saved::Legacy));
    r.sql("DELETE FROM main.test_file_keys; UPDATE main.known_states SET fingerprint='B'");
    r.accept(&p, "FAIL -> FAIL");
    r.close();
}

const NEW: &str =
    "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES
    (2,'test','app','at','at cut',0,2), (3,'test','app','late','later',0,2),
    (4,'test','app','prior','from pass',0,2), (5,'test','app','pass','quiet',0,2),
    (6,'test','app','moved','new key',0,2);
    INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,observed_at,fingerprint) VALUES
    ('@wt',2,'fail','stale',1,'at'), ('@wt',3,'fail','stale',2,'late'),
    ('@wt',4,'fail','stale',1,'history'), ('@wt',5,'pass','stale',1,NULL),
    ('@wt',6,'fail','stale',1,'moved');
    INSERT INTO transitions VALUES(1,'@wt',4,'pass-to-fail','pass','fail',NULL,'history',1,1);
    INSERT INTO main.test_file_keys VALUES('@wt','app','moved','L',2,NULL);
    INSERT INTO revisions VALUES('@wt',2,2,NULL,0,'watch','[]');";

#[test]
fn only_an_untold_birth_through_the_saved_revision_wakes_during_refinement() {
    let r = Rig::new();
    let p = r.end(Idle {
        new_test_files: true,
        owed: [("app\0moved".into(), Saved::Key(Some("K".into())))].into(),
        revision: Some(1),
        handoff_ms: None,
    });
    r.sql(FAIL); // An implied pass at registration, not a first observation.
    r.sql(NEW);
    let lease = r.book.reserve(&p, by()).unwrap();
    let d = r.read().unwrap().prepared;
    let text = d.text.unwrap();
    let s = text.as_str().unwrap();
    assert!(s.contains("at cut") && s.contains("stale"), "{s}");
    assert!(
        !s.contains("PASS -> FAIL") && !s.contains("new key") && !s.contains("later"),
        "{s}"
    );
    let tests = d.bundle.tests.as_ref().unwrap();
    assert!(tests.advance.is_none());
    assert_eq!(tests.updates.len(), 1);
    assert_eq!(tests.updates[0].0, 2);
    let id = r.book.offer(lease, d.bundle).unwrap();
    r.book.verdict(&p, &id, true, 11, by()).unwrap().unwrap();
    r.inspect(|tx| {
        let v = r.consumer.view(tx)?;
        assert_eq!(v.told(1).unwrap().told_at, 2);
        assert_eq!(v.told(2).unwrap().fingerprint.as_deref(), Some("at"));
        for id in 3..=6 {
            assert!(v.told(id).is_none());
        }
        Ok(())
    });
    r.close();
}

#[test]
fn rekey_and_unlisted_birth_without_refinement_are_silent() {
    let r = Rig::new();
    let p = r.end(at_k());
    r.sql(FAIL);
    r.sql("UPDATE main.test_file_keys SET key='L'");
    r.sql(NEW);
    r.quiet(&p);
    r.close();
}

#[test]
fn torn_identity_or_inventory_overflow_refuses_the_whole_read() {
    let r = Rig::new();
    let p = r.end(at_k());
    r.sql(FAIL);
    let lease = r.book.reserve(&p, by()).unwrap();
    r.unproved(
        "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<32768)
           INSERT INTO main.test_file_keys SELECT '@wt','other',cast(i AS TEXT),NULL,1,NULL FROM n",
    );
    assert!(r.read().is_err());
    r.unproved("DELETE FROM main.test_file_keys WHERE project='other' AND path='32768'");
    assert!(r.read().unwrap().prepared.vote);
    r.unproved("DELETE FROM checks WHERE id=1");
    assert!(r.read().is_err());
    r.book.release(lease).unwrap();
    r.close();
}

#[test]
fn a_retired_failure_is_not_a_first_observation() {
    let r = Rig::new();
    let p = r.end(at_k());
    r.sql(FAIL);
    let p = r.accept(&p, "PASS -> FAIL");
    let p = r.end_on(
        &p,
        Idle {
            new_test_files: true,
            revision: Some(1),
            ..Default::default()
        },
    );
    r.sql("DELETE FROM main.known_states");
    r.quiet(&p);
    let p = r.end_on(&p, at_k());
    let lease = r.book.reserve(&p, by()).unwrap();
    let d = r.read().unwrap().prepared;
    assert!(d.vote && d.text.is_some());
    assert_eq!(d.bundle.tests.as_ref().unwrap().updates, [(1, None)]);
    let id = r.book.offer(lease, d.bundle).unwrap();
    r.book.verdict(&p, &id, true, 11, by()).unwrap().unwrap();
    assert_eq!(r.inspect(|tx| Ok(r.consumer.view(tx)?.told(1))), None);
    r.close();
}

#[test]
fn a_racing_turn_change_rejects_the_whole_vote_including_the_test_view() {
    use squeal_daemon::settlement::{Action, Error};
    let r = Rig::new();
    let p = r.end(at_k());
    r.sql(FAIL);
    let lease = r.book.reserve(&p, by()).unwrap();
    let d = r.read().unwrap().prepared;
    let id = r.book.offer(lease, d.bundle).unwrap();
    let same = r
        .book
        .immediate(
            &p,
            &r.consumer,
            Action::CountHold { holds: 0 },
            by(),
            |_| Ok(true),
        )
        .unwrap();
    assert_eq!(same.turn(), p.turn());
    assert!(matches!(
        r.book.verdict(&p, &id, true, 11, by()),
        Err(Error::Stale)
    ));
    let turn = r.inspect(|tx| r.consumer.turn(tx));
    assert!(turn.idle.is_some());
    assert_eq!(turn.holds, 1);
    let next = r.accept(&same, "PASS -> FAIL");
    assert_eq!(next.turn(), p.turn() + 1);
    assert_eq!(r.inspect(|tx| r.consumer.turn(tx)).holds, 1);
    r.close();
}
