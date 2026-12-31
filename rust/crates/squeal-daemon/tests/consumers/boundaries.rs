use super::*;
use squeal_hooks::Harness;
use squeal_json::{JsString, object};

#[test]
fn killed_registration_repeats_once_with_the_original_primer_choice() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    for (h, origin, expected) in [
        (Harness::Codex, start("resume"), false),
        (Harness::ClaudeCode, start("startup"), true),
        (Harness::Pi, start("new"), false),
        (Harness::Pi, Origin::InTurn { primed: false }, true),
        (Harness::Pi, Origin::InTurn { primed: true }, false),
        (Harness::OpenCode, Origin::Register, false),
    ] {
        let c = write(&writers, move |tx| {
            Ok(open(tx, &main_key(), &origin, &Facts::new(1, h))?.consumer)
        });
        let again = write(&writers, move |tx| {
            let old = c.read(tx, Slot::RegistrationOwed)?;
            assert_eq!(old.primer(), Some(expected));
            let again = c.repeat_owed(tx, &Facts::new(2, h))?.unwrap();
            assert!(!apply(tx, &[old.clear()])?);
            assert!(again.turn(tx)?.idle.is_none());
            Ok(again)
        });
        write(&writers, move |tx| {
            let owed = again.read(tx, Slot::RegistrationOwed)?;
            assert_eq!(owed.primer(), Some(expected));
            assert!(apply(tx, &[owed.clear()])?);
            assert!(again.repeat_owed(tx, &Facts::new(3, h))?.is_none());
            assert!(again.end(tx, 4)?);
            Ok(())
        });
    }
    writers.close().unwrap();
}

#[test]
fn pending_turn_key_and_handoff_bytes_and_unchanged_sibling() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        let c = open_at_stop(tx, &main_key(), &facts(10))?.unwrap();
        assert!(c.read(tx, Slot::RegistrationOwed)?.primer().is_none());
        let p = open(tx, &peer(), &start("startup"), &facts(11))?.consumer;
        let file = JsString::from("app\0x");
        let idle = Turn {
            idle: Some(Idle {
                files: vec![file.clone()],
                new_files: false,
                keys: Some(vec![(file, Some("K".into()))]),
                revision: Some(1),
                handoff_at: Some(20),
            }),
            holds: 1,
        };
        let a = c.patch(tx, Change::Turn(idle.clone()))?;
        let b = p.patch(
            tx,
            Change::Turn(Turn {
                idle: None,
                holds: 2,
            }),
        )?;
        let raw = || {
            tx.query_row("SELECT value FROM meta WHERE key='turn:root'", [], |r| {
                r.get::<_, String>(0)
            })
        };
        assert!(apply(tx, &[b])?);
        assert_eq!(
            raw()?,
            r#"{"session\nmain":{"turn":"in-turn"},"other\nmain":{"turn":"in-turn","stopHolds":2}}"#
        );
        assert!(apply(tx, &[a])?);
        assert_eq!(
            raw()?,
            r#"{"session\nmain":{"turn":"idle","testFiles":["app\u0000x"],"newTestFiles":false,"keys":{"app\u0000x":"K"},"revision":1,"handoff":{"at":20},"stopHolds":1},"other\nmain":{"turn":"in-turn","stopHolds":2}}"#
        );
        assert!(c.turn(tx)? == idle);
        let prompt = c.patch(
            tx,
            Change::Turn(Turn {
                idle: None,
                holds: 0,
            }),
        )?;
        let delayed = c.patch(
            tx,
            Change::Turn(Turn {
                idle: None,
                holds: 2,
            }),
        )?;
        assert!(p.end(tx, 21)?);
        assert!(apply(tx, &[prompt])?);
        assert!(!apply(tx, &[delayed])?);
        assert_eq!(raw()?, r#"{"session\nmain":{"turn":"in-turn"}}"#);
        Ok(())
    });
    writers.close().unwrap();
}

#[test]
fn re_registration_ends_lateness_only_on_new_failure_not_diagnostic_change() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        state(tx, 1, "fail")?;
        let mut f = facts(10);
        f.unlisted = true;
        f.slow_tier = Some("[1,0,1,0,1,null]".into());
        let c = open(tx, &main_key(), &start("startup"), &f)?.consumer;
        assert!(apply(tx, &[c.patch(tx, Change::Late(0))?])?);
        tx.execute(
            "UPDATE main.known_states SET fingerprint='G' WHERE check_id=1",
            [],
        )?;
        let d = open(tx, &main_key(), &start("resume"), &f)?.consumer;
        assert_eq!(
            d.read(tx, Slot::Late)?.stored().unwrap(),
            &squeal_json::Value::Int(0)
        );
        assert_eq!(
            d.read(tx, Slot::CountsOwed)?.stored().unwrap().as_bool(),
            Some(true)
        );
        state(tx, 2, "fail")?;
        let back = open(tx, &main_key(), &start("resume"), &facts(11))?.consumer;
        assert_eq!(
            back.read(tx, Slot::Late)?.stored(),
            Some(&object! {"ended"=>0})
        );
        assert!(back.read(tx, Slot::CountsOwed)?.stored().is_none());
        assert!(back.read(tx, Slot::SlowTier)?.stored().is_none());
        Ok(())
    });
    writers.close().unwrap();
}

#[test]
fn a_guard_requires_the_observed_turn_without_rewriting_it() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        let c = open(tx, &main_key(), &start("startup"), &facts(1))?.consumer;
        let guard = c.read(tx, Slot::Turn)?.guard();
        let total = tx.total_changes();
        assert!(apply(tx, std::slice::from_ref(&guard))?);
        assert_eq!(total, tx.total_changes());
        let held = c.view(tx)?;
        let clear = c.read(tx, Slot::RegistrationOwed)?.clear();
        let prompt = c.patch(
            tx,
            Change::Turn(Turn {
                idle: None,
                holds: 0,
            }),
        )?;
        assert!(apply(tx, &[prompt])?);
        assert!(!held.commit(tx, &[], &[guard, clear])?);
        assert_eq!(c.read(tx, Slot::RegistrationOwed)?.primer(), Some(true));
        Ok(())
    });
    writers.close().unwrap();
}

#[test]
fn invalid_identity_or_unreadable_evidence_cannot_overwrite_a_sibling() {
    assert!(Key::new("root", "one\ntwo", "main").is_err());
    assert!(Key::new("root", "one", "two\nmain").is_err());
    assert!(Key::new("root", "s\0x", "main").is_err());
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        let c = open(tx, &main_key(), &start("startup"), &facts(1))?.consumer;
        let clear = c.read(tx, Slot::RegistrationOwed)?.clear();
        tx.execute(
            "UPDATE meta SET value='{' WHERE key='registration-owed:root'",
            [],
        )?;
        let total = tx.total_changes();
        assert!(apply(tx, &[clear]).is_err());
        assert_eq!(total, tx.total_changes());
        tx.execute(
            "UPDATE meta SET value='{}' WHERE key='dev.consumer-generation:root'",
            [],
        )?;
        assert!(main_key().resolve(tx).is_err());
        Ok(())
    });
    writers.close().unwrap();
}
