use super::*;

#[test]
fn identical_end_replaces_only_the_accepted_handoff_not_the_waiting_entry() {
    let r = Rig::new();
    let (p, c) = r.register("one");
    let turn = r.read(|tx| c.turn_stamp(tx));
    let (p, _) = r
        .book
        .record_wait_stamped(&p, &turn, end(), |_| Ok(true))
        .unwrap();
    assert!(r.read(|tx| c.handoff_stamp(tx)).is_none());
    let finish = || {
        r.book
            .immediate(&p, &c, end_turn(), end(), |_| Ok(true))
            .unwrap()
    };
    let first = finish();
    let stamp = r.read(|tx| c.handoff_stamp(tx)).unwrap();
    let before = r.read(|tx| c.turn(tx));
    let second = finish();
    assert_eq!(first.turn(), second.turn());
    r.read(|tx| {
        assert!(turn.current(tx)?);
        assert!(c.turn(tx)? == before);
        assert!(!stamp.current(tx, &c)?);
        assert!(c.read(tx, Slot::StopWait)?.waits(Harness::ClaudeCode));
        Ok(())
    });
}
