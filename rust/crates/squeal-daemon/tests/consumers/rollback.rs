use super::*;

fn handoff(tx: &Transaction<'_>, key: &Key) -> Result<Pin> {
    let pin = open(tx, key, &start("startup"), &facts(10))?.consumer;
    let turn = Turn {
        idle: Some(Idle {
            handoff_at: Some(20),
            ..Idle::default()
        }),
        holds: 0,
    };
    assert!(apply(tx, &[pin.patch(tx, Change::Turn(turn))?])?);
    Ok(pin)
}

#[test]
fn stable_can_replace_add_or_clear_a_stop_handoff_between_native_owners() {
    for (prior, turn) in [
        (true, r#"{"turn":"idle","revision":4,"handoff":{"at":30}}"#),
        (false, r#"{"turn":"idle","revision":4,"handoff":{"at":30}}"#),
        (true, r#"{"turn":"in-turn"}"#),
    ] {
        let (_tmp, scratch, _guard) = fixture_in(true);
        let w = Writers::open(&scratch).unwrap();
        let (pin, sibling, stamp) = write(&w, move |tx| {
            state(tx, 1, "fail")?;
            let pin = if prior {
                handoff(tx, &main_key())?
            } else {
                open(tx, &main_key(), &start("startup"), &facts(10))?.consumer
            };
            let sibling = handoff(tx, &peer())?;
            let stamp = sibling.handoff_stamp(tx)?.unwrap();
            // Stable writes the shared turn but knows nothing of native waiter stamps.
            tx.execute(
                r#"UPDATE meta SET value=json_set(value, '$."session\nmain"', json(?))
                   WHERE key='turn:root'"#,
                [turn],
            )?;
            assert!(pin.handoff_stamp(tx).is_err());
            Ok((pin, sibling, stamp))
        });
        w.close().unwrap();
        let w = Writers::open(&scratch).unwrap();
        write(&w, move |tx| {
            assert!(pin.current(tx)?);
            assert!(stamp.current(tx, &sibling)?);
            assert_eq!(pin.view(tx)?.told(1).unwrap().told_at, 10);
            let resumed = pin.turn(tx).expect("the next hook can read the turn");
            assert!(pin.handoff_stamp(tx)?.is_none());
            assert_eq!(resumed.idle.is_some(), turn.contains("idle"));
            if let Some(idle) = resumed.idle {
                assert_eq!(idle.revision, Some(4));
                assert_eq!(idle.handoff_at, None);
            }
            Ok(())
        });
        w.close().unwrap();
    }
}
