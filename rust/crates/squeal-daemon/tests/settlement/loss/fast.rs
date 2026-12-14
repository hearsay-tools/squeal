use super::*;

#[test]
fn fast_block_with_news_nests_count_or_child_clear_under_one_vote() {
    for agent in ["main", "child"] {
        for idle in [false, true] {
            let r = Rig::new();
            let (mut p, c) = paid_agent(&r, agent);
            let apply = |p: &Pin, a| r.book.immediate(p, &c, a, end(), |_| Ok(true)).unwrap();
            if idle {
                apply(&p, handoff());
            } else {
                p = apply(&p, Action::Resume);
            }
            let child = agent == "child";
            if child {
                apply(&p, Action::Leaving(Some(3)));
            } else {
                apply(&p, Action::CountHold { holds: 0 });
            }
            let prior = r.read(|tx| c.turn(tx));
            for accepted in [false, true] {
                let lease = r.book.reserve(&p, end()).unwrap();
                let bundle = r.read(|tx| news(tx, &c, true));
                let bundle = r.read(|tx| {
                    if child {
                        bundle.clear_marked_at_stop(tx, c.leave_stamp(tx)?.unwrap(), |_| Ok(true))
                    } else {
                        bundle.count_at_stop(tx, 1, |_| Ok(true))
                    }
                });
                let id = r.book.offer(lease, bundle).unwrap();
                let vote = r.book.verdict(&p, &id, accepted, 5, end()).unwrap();
                assert_news(&r, &c, accepted);
                let next = r.read(|tx| c.turn(tx));
                let mark = r.read(|tx| c.read(tx, Slot::Leaving));
                if accepted {
                    let settled = vote.unwrap();
                    assert_eq!(settled.pin.turn(), p.turn() + u64::from(idle));
                    assert_eq!(next.holds, if child { 0 } else { 2 });
                    assert!(next.idle.is_none());
                    assert!(mark.stored().is_none());
                } else {
                    assert!(vote.is_none());
                    assert!(next == prior);
                    assert_eq!(mark.stored().is_some(), child);
                }
                assert!(matches!(
                    r.book.verdict(&p, &id, true, 5, end()),
                    Err(Error::Stale)
                ));
            }
        }
    }
}

#[test]
fn reject_stale_decisions_and_second_effects_before_offer() {
    for agent in ["main", "child"] {
        let r = Rig::new();
        let (p, c) = paid_agent(&r, agent);
        let apply = |action| {
            r.book
                .immediate(&p, &c, action, end(), |_| Ok(true))
                .unwrap()
        };
        apply(Action::Leaving(Some(3)));
        let stale = r.read(|tx| c.leave_stamp(tx)).unwrap();
        apply(Action::Leaving(Some(3)));
        let stamp = r.read(|tx| c.leave_stamp(tx)).unwrap();
        let lease = r.book.reserve(&p, end()).unwrap();
        r.read(|tx| {
            let stop = || news(tx, &c, true);
            assert!(stop()?.count_at_stop(tx, 1, |_| Ok(true)).is_err());
            assert!(
                stop()?
                    .clear_marked_at_stop(tx, stale, |_| Ok(true))
                    .is_err()
            );
            assert!(stop()?.count_at_stop(tx, 0, |_| Ok(false)).is_err());
            assert!(
                stop()?
                    .clear_marked_at_stop(tx, stamp, |_| Ok(false))
                    .is_err()
            );
            assert!(
                news(tx, &c, false)?
                    .count_at_stop(tx, 0, |_| Ok(true))
                    .is_err()
            );
            let count = stop()?.count_at_stop(tx, 0, |_| Ok(true));
            let clear = stop()?.clear_marked_at_stop(tx, stamp, |_| Ok(true));
            if agent == "main" {
                assert!(clear.is_err());
                assert!(count?.count_at_stop(tx, 0, |_| Ok(true)).is_err());
            } else {
                assert!(count.is_err());
                assert!(
                    clear?
                        .clear_marked_at_stop(tx, stamp, |_| Ok(true))
                        .is_err()
                );
            }
            Ok(())
        });
        let prepared = r.read(|tx| news(tx, &c, true));
        // Same pin, count and idle flag, but not the same idle evidence.
        replace_idle(&r, &c);
        r.read(|tx| {
            let nested = if agent == "main" {
                prepared.count_at_stop(tx, 0, |_| Ok(true))
            } else {
                prepared.clear_marked_at_stop(tx, stamp, |_| Ok(true))
            };
            assert!(nested.is_err());
            Ok(())
        });
        r.book.release(lease).unwrap();
        assert_news(&r, &c, false);
    }
}

fn replace_idle(r: &Rig, c: &consumers::Pin) {
    let c = c.clone();
    r.write(move |tx| {
        let mut turn = c.turn(tx)?;
        turn.idle.as_mut().unwrap().files.push("a\0new".into());
        let change = c.patch(tx, consumers::Change::Turn(turn))?;
        assert!(consumers::apply(tx, &[change])?);
        Ok(())
    });
}

#[test]
fn stale_vote_cannot_overwrite_turn_or_mark_or_charge_contact_and_news() {
    enum Movement {
        Mark,
        Idle,
        Count,
    }
    for agent in ["main", "child"] {
        for movement in [Movement::Mark, Movement::Idle, Movement::Count] {
            let r = Rig::new();
            let (mut p, c) = paid_agent(&r, agent);
            let apply = |p: &Pin, a| r.book.immediate(p, &c, a, end(), |_| Ok(true)).unwrap();
            if !matches!(movement, Movement::Idle) {
                p = apply(&p, Action::Resume);
            }
            if agent == "child" {
                apply(&p, Action::Leaving(Some(3)));
            }
            let lease = r.book.reserve(&p, end()).unwrap();
            let bundle = r.read(|tx| {
                let bundle = news(tx, &c, true)?;
                if agent == "main" {
                    bundle.count_at_stop(tx, 0, |_| Ok(true))
                } else {
                    bundle.clear_marked_at_stop(tx, c.leave_stamp(tx)?.unwrap(), |_| Ok(true))
                }
            });
            let id = r.book.offer(lease, bundle).unwrap();
            match movement {
                Movement::Idle => replace_idle(&r, &c),
                Movement::Mark => {
                    apply(&p, Action::Leaving(Some(4)));
                }
                Movement::Count => {
                    apply(&p, Action::CountHold { holds: 0 });
                }
            }
            let before = r.read(|tx| c.turn(tx));
            let mark = r.read(|tx| c.read(tx, Slot::Leaving));
            assert!(matches!(
                r.book.verdict(&p, &id, true, 5, end()),
                Err(Error::Stale)
            ));
            assert_news(&r, &c, false);
            assert!(r.read(|tx| c.turn(tx)) == before);
            assert_eq!(
                r.read(|tx| c.read(tx, Slot::Leaving)).stored(),
                mark.stored()
            );
        }
    }
}

#[test]
fn same_ms_prompt_and_replacement_fence_a_held_fast_increment_even_at_zero() {
    for replace in [false, true] {
        let r = Rig::new();
        let (p, c) = paid(&r);
        let lease = r.book.reserve(&p, end()).unwrap();
        let bundle = r.read(|tx| news(tx, &c, true)?.count_at_stop(tx, 0, |_| Ok(true)));
        let id = r.book.offer(lease, bundle).unwrap();
        let (new, current) = if replace {
            r.book.revoke(&p).unwrap();
            let (new, current) = r.register("a");
            assert_eq!(current.registered_at(), c.registered_at());
            assert!(current.generation() != c.generation());
            (new, current)
        } else {
            let prior = r.read(|tx| c.read(tx, Slot::Turn));
            let new = r
                .book
                .immediate(&p, &c, Action::ResetPrompt, end(), |_| Ok(true))
                .unwrap();
            assert_eq!(r.read(|tx| c.read(tx, Slot::Turn)).stored(), prior.stored());
            (new, c)
        };
        for pin in [&p, &new] {
            assert!(matches!(
                r.book.verdict(pin, &id, true, 5, end()),
                Err(Error::Stale)
            ));
        }
        assert_eq!(r.read(|tx| current.turn(tx)).holds, 0);
        assert_news(&r, &current, false);
    }
}

#[test]
fn matching_votes_race_for_one_increment_and_never_rerun_the_decision() {
    let r = Rig::new();
    let (p, c) = paid(&r);
    let lease = r.book.reserve(&p, end()).unwrap();
    let bundle = r.read(|tx| {
        news(tx, &c, true)?.count_at_stop(tx, 0, |tx| {
            Ok(!c.read(tx, Slot::StopWait)?.waits(Harness::ClaudeCode))
        })
    });
    let id = r.book.offer(lease, bundle).unwrap();
    // Recording a late waiter would now change the decision, not what was shown.
    r.book
        .immediate(&p, &c, Action::RecordWait, end(), |_| Ok(true))
        .unwrap();
    let barrier = std::sync::Barrier::new(2);
    let accept = || {
        barrier.wait();
        r.book.verdict(&p, &id, true, 5, end())
    };
    let won = |v| match v {
        Ok(Some(_)) => true,
        Err(Error::Busy | Error::Stale) => false,
        _ => panic!("unexpected verdict"),
    };
    thread::scope(|s| {
        let t = s.spawn(accept);
        assert_ne!(won(accept()), won(t.join().unwrap()));
    });
    assert_news(&r, &c, true);
    assert_eq!(r.read(|tx| c.turn(tx)).holds, 1);
    assert!(r.read(|tx| Ok(c.read(tx, Slot::StopWait)?.waits(Harness::ClaudeCode))));
}
