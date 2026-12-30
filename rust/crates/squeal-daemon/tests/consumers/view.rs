use super::*;
use squeal_engine::outcomes::Outcome::*;

#[test]
fn compact_keeps_implicit_pass_and_later_birth_is_not_pass() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        for (i, s) in ["pass", "unknown", "skip", "fail"].iter().enumerate() {
            state(tx, i as i64, s)?;
        }
        let c = open(tx, &main_key(), &start("startup"), &facts(10))?.consumer;
        let v = c.view(tx)?;
        assert_eq!(v.stored().len(), 3);
        assert_eq!(v.told(0).unwrap().outcome, Pass);
        assert_eq!(v.told(3).unwrap().fingerprint.as_deref(), Some("F"));
        state(tx, 0, "fail")?;
        state(tx, 4, "pass")?;
        tx.execute("DELETE FROM known_states WHERE check_id=0", [])?;
        state(tx, 0, "fail")?;
        for source in ["compact", "reload"] {
            let kept = open(tx, &main_key(), &start(source), &facts(11))?;
            assert!(kept.kept && kept.consumer == c);
            let view = c.view(tx)?;
            assert_eq!(view.told(0), None);
            assert_eq!(view.told(4), None);
        }
        Ok(())
    });
    writers.close().unwrap();
}

#[test]
fn reverse_votes_record_only_the_shown_view_and_keep_peer_changes() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    let (a, b) = write(&writers, |tx| {
        state(tx, 1, "pass")?;
        let a = open(tx, &main_key(), &start("startup"), &facts(10))?.consumer;
        let b = open(tx, &peer(), &start("startup"), &facts(10))?.consumer;
        state(tx, 1, "fail")?;
        let prepared = |c: Pin| -> Result<_> {
            let v = c.view(tx)?;
            assert_eq!(v.told(1).unwrap().outcome, Pass);
            Ok((v, c.read(tx, Slot::RegistrationOwed)?.clear()))
        };
        Ok((prepared(a)?, prepared(b)?))
    });
    write(&writers, move |tx| {
        let shown = [(
            1,
            Some(Entry {
                outcome: Fail,
                fingerprint: Some("F".into()),
                told_at: 20,
            }),
        )];
        state(tx, 1, "pass")?;
        assert!(b.0.commit(tx, &shown, std::slice::from_ref(&b.1))?);
        assert!(a.0.commit(tx, &shown, std::slice::from_ref(&a.1))?);
        assert!(!a.0.commit(tx, &[(1, None)], &[])?);
        for key in [main_key(), peer()] {
            let c = key.resolve(tx)?.unwrap();
            assert_eq!(c.read(tx, Slot::RegistrationOwed)?.primer(), None);
            assert_eq!(c.view(tx)?.told(1).unwrap().outcome, Fail);
        }
        Ok(())
    });
    writers.close().unwrap();
}

#[test]
fn abandoned_failure_does_not_consume_recovery_or_later_birth() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    let c = write(&writers, |tx| {
        let c = open(tx, &main_key(), &start("startup"), &facts(10))?.consumer;
        state(tx, 1, "pass")?;
        let v = c.view(tx)?;
        state(tx, 2, "fail")?;
        let pass = Entry {
            outcome: Pass,
            fingerprint: None,
            told_at: 11,
        };
        assert!(v.commit_complete(tx, &[(1, Some(pass))], &[], 11)?);
        assert!(c.view(tx)?.stored().is_empty());
        assert_eq!(c.view(tx)?.told(2), None);
        state(tx, 1, "fail")?;
        let abandoned = c.view(tx)?;
        assert_eq!(abandoned.told(1).unwrap().outcome, Pass);
        Ok(c)
    });
    write(&writers, move |tx| {
        state(tx, 1, "pass")?;
        assert_eq!(c.view(tx)?.told(1).unwrap().outcome, Pass);
        let held = c.view(tx)?;
        let replacement = open(tx, &main_key(), &start("resume"), &facts(10))?.consumer;
        assert!(!held.commit(tx, &[(2, None)], &[])?);
        assert_eq!(replacement.view(tx)?.told(2).unwrap().outcome, Fail);
        Ok(())
    });
    writers.close().unwrap();
}

#[test]
fn vote_with_a_stale_mark_or_slot_makes_no_partial_change() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        let c = open(tx, &main_key(), &start("startup"), &facts(10))?.consumer;
        state(tx, 1, "pass")?;
        let old = c.view(tx)?;
        let clear = c.read(tx, Slot::RegistrationOwed)?.clear();
        let pass = Entry {
            outcome: Pass,
            fingerprint: None,
            told_at: 11,
        };
        assert!(
            c.view(tx)?
                .commit_complete(tx, &[(1, Some(pass))], &[], 11)?
        );
        assert!(!old.commit(tx, &[], std::slice::from_ref(&clear))?);
        assert_eq!(c.read(tx, Slot::RegistrationOwed)?.primer(), Some(true));
        let v = c.view(tx)?;
        assert!(apply(tx, std::slice::from_ref(&clear))?);
        let fail = Entry {
            outcome: Fail,
            fingerprint: Some("F".into()),
            told_at: 12,
        };
        assert!(!v.commit(tx, &[(1, Some(fail))], &[clear])?);
        assert!(c.view(tx)?.stored().is_empty());
        Ok(())
    });
    writers.close().unwrap();
}

/// 032-906: the hook began at 10 and this write comes later. A failure is told
/// as of its own last step. Any other outcome is not named: its steps stay news.
#[test]
fn a_failure_is_told_as_of_its_own_last_step() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        let steps: [(&str, &[i64]); 5] = [
            ("fail", &[4, 30, 20]),
            ("fail", &[4]),
            ("fail", &[]),
            ("unknown", &[4, 40]),
            ("skip", &[40]),
        ];
        for (id, (outcome, steps)) in steps.iter().enumerate() {
            state(tx, id as i64, outcome)?;
            for at in *steps {
                tx.execute(
                    "INSERT INTO transitions(worktree_id,check_id,kind,to_outcome,revision,at)
                     VALUES('root',?,'pass-to-fail','fail',1,?)",
                    [id as i64, *at],
                )?;
            }
        }
        // Another worktree fails later.
        tx.execute(
            "INSERT INTO transitions(worktree_id,check_id,kind,to_outcome,revision,at)
             VALUES('other',1,'pass-to-fail','fail',1,50)",
            [],
        )?;
        let start = open(tx, &main_key(), &start("startup"), &facts(10))?.consumer;
        let stop = open_at_stop(tx, &peer(), &facts(10))?.unwrap();
        for pin in [start, stop] {
            let view = pin.view(tx)?;
            let told: Vec<_> = view.stored().values().map(|e| e.told_at).collect();
            assert_eq!(told, [20, 10, 10, 10, 10]);
        }
        Ok(())
    });
    writers.close().unwrap();
}

#[test]
fn review1176_optional_cache_race_preserves_a_delivery_and_the_newer_cache() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        let c = open(tx, &main_key(), &start("startup"), &facts(10))?.consumer;
        let cache = c.patch(tx, Change::EditProgress(squeal_json::object! {"closed"=>1}))?;
        let revision = c.patch(tx, Change::Revision(2))?;
        let newer = squeal_json::object! {"closed"=>2};
        assert!(apply(
            tx,
            &[c.patch(tx, Change::EditProgress(newer.clone()))?]
        )?);
        assert!(
            apply(tx, &[revision, cache])?,
            "optional cache rejected delivery"
        );
        assert_eq!(c.read(tx, Slot::Revision)?.stored(), Some(&2.into()));
        assert_eq!(c.read(tx, Slot::EditProgress)?.stored(), Some(&newer));
        // Mandatory cursor and said changes still fence an obsolete receipt.
        let guard = c.read(tx, Slot::Edits)?.guard();
        assert!(apply(
            tx,
            &[c.patch(
                tx,
                Change::Edits {
                    since: 2,
                    said: true
                }
            )?]
        )?);
        assert!(!apply(tx, &[guard])?);
        Ok(())
    });
    writers.close().unwrap();
}
