use super::*;
use squeal_engine::outcomes::Outcome::*;

#[test]
fn compact_keeps_implicit_pass_and_later_birth_is_not_pass() {
    let (_tmp, scratch) = fixture();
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
    let (_tmp, scratch) = fixture();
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
