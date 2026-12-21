//! Weights follow executing work through the bridge's lifetimes: claims,
//! never stages; provisional releases, shrink, away and back; unleased
//! work, never quiet demand; same-key incarnations sharing one share; and
//! retirement weighed to zero first, so survivors are not overcharged.

use squeal_scheduler::capacity::{Back, Entitlement};
use squeal_scheduler::{Allocation, Kind};

use crate::common::Runtime;
use crate::rig::*;

#[test]
fn a_claim_weighs_from_its_round_and_a_stage_never_does() {
    let rt = Runtime::new("ac-claim");
    let mut rig = Rig::new(Src::Tree, 3.0, 0.0);
    let (mut a, mut b) = (rig.admit(), rig.admit());
    rig.register(&a, &rt, config("a"));
    rig.register(&b, &rt, config("b"));
    assert_eq!(rig.weighed(), vec![("a".into(), 0), ("b".into(), 0)]);
    // Quiet demand is a queue, not work.
    b.expect_backlog(5);
    offer(&mut a, rig.now(), backlog(3));
    rig.round();
    assert_eq!(rig.agent.counts().staged, 1);
    assert_eq!(rig.weighed(), vec![("a".into(), 0), ("b".into(), 0)]);
    assert_eq!(launch(&mut a, rig.now(), backlog(3), None), 3);
    rig.round();
    assert_eq!(rig.weighed(), vec![("a".into(), 3), ("b".into(), 0)]);
    // B's stage lapses with no owner call: never weighed.
    b.expect_backlog(0);
    offer(&mut b, rig.now(), backlog(1));
    rig.round();
    assert_eq!(rig.agent.counts().staged, 2);
    assert_eq!(rig.weighed(), vec![("a".into(), 3), ("b".into(), 0)]);
    rig.advance(250);
    rig.round();
    assert_eq!(rig.weighed(), vec![("a".into(), 3), ("b".into(), 0)]);
    // A alone had workers: the whole tree is its.
    rig.refresh();
    assert_eq!(cores(&rt, "a"), Some(3.0));
    ack(&mut a, rig.now());
    rig.round();
    assert_eq!(rig.weighed(), vec![("a".into(), 0), ("b".into(), 0)]);
}

#[test]
fn a_provisional_claim_weighs_until_its_turn_unwinds() {
    // The gap the bridge leaves: a claim counts before its turn settles.
    let rt = Runtime::new("ac-unwind");
    let mut rig = Rig::new(Src::Tree, 2.0, 0.0);
    let mut a = rig.admit();
    rig.register(&a, &rt, config("a"));
    offer(&mut a, rig.now(), backlog(2));
    rig.round();
    let mut turn = a.turn(rig.now());
    assert_eq!(turn.offer(backlog(2)).map(|g| g.workers), Some(2));
    rig.round();
    assert_eq!(rig.weighed(), vec![("a".into(), 2)]);
    drop(turn);
    rig.round();
    assert_eq!(rig.weighed(), vec![("a".into(), 0)]);
}

#[test]
fn a_shrink_an_unleased_edit_and_away_and_back_reweigh() {
    let rt = Runtime::new("ac-shrink");
    let mut rig = Rig::new(Src::Tree, 2.0, 0.0);
    let mut a = rig.admit();
    rig.register(&a, &rt, config("a"));
    offer(&mut a, rig.now(), backlog(4));
    rig.round();
    // Four claimed, one launched locally: the excess goes back.
    assert_eq!(launch(&mut a, rig.now(), backlog(4), Some(1)), 4);
    rig.round();
    assert_eq!(rig.weighed(), vec![("a".into(), 1)]);
    ack(&mut a, rig.now());
    rig.round();
    // An unleased edit of three files.
    edit(&mut a, rig.now(), 3);
    rig.round();
    assert_eq!(rig.weighed(), vec![("a".into(), 3)]);
    ack(&mut a, rig.now());
    rig.round();
    assert_eq!(rig.weighed(), vec![("a".into(), 0)]);
    // A leased tier of two goes away and comes back.
    offer(&mut a, rig.now(), backlog(2));
    rig.round();
    assert_eq!(launch(&mut a, rig.now(), backlog(2), None), 2);
    rig.round();
    assert_eq!(rig.weighed(), vec![("a".into(), 2)]);
    let (w0, w1) = (work(0), work(1));
    let running = tier(Kind::Backlog, Allocation::Local(2), 2);
    let permit = a.handoff().flight(Entitlement::of(&running, &[&w0, &w1]));
    permit.away();
    rig.round();
    assert_eq!(
        rig.weighed(),
        vec![("a".into(), 0)],
        "away: nothing runs here"
    );
    let mut back = permit.back();
    for _ in 0..3 {
        if matches!(back, Back::Leased(_)) {
            break;
        }
        rig.round();
        back = permit.back();
    }
    assert_eq!(back, Back::Leased(2));
    rig.round();
    assert_eq!(rig.weighed(), vec![("a".into(), 2)], "back: runs again");
    permit.cancel();
    rig.round();
    assert_eq!(rig.weighed(), vec![("a".into(), 0)]);
}

#[test]
fn a_dropped_root_weighs_zero_before_it_retires_so_the_survivor_is_not_overcharged() {
    let rt = Runtime::new("ac-drop");
    let mut rig = Rig::new(Src::Tree, 4.0, 0.0);
    let (mut a, mut b) = (rig.admit(), rig.admit());
    rig.register(&a, &rt, config("a"));
    rig.register(&b, &rt, config("b"));
    edit(&mut a, rig.now(), 2);
    edit(&mut b, rig.now(), 2);
    rig.round();
    rig.refresh();
    assert_eq!((cores(&rt, "a"), cores(&rt, "b")), (Some(2.0), Some(2.0)));
    // B drops 300 ms into a window, too soon for a new sample.
    let reads = rig.reads();
    rig.advance(300);
    rig.set(Some(2.0), None);
    drop(b);
    rig.round();
    assert_eq!(rig.reads(), reads, "no sample within 500 ms");
    assert_eq!(rig.weighed(), vec![("a".into(), 2)]);
    rig.advance(700);
    rig.round();
    assert_eq!(rig.reads(), reads + 1);
    rig.refresh();
    // The 1 s window averages 2.6 cores; A had half of it for 300 ms and
    // all of it for 700: 2.6 * 0.85, then 2 for 10 s: 2.019, stated 2.02.
    // Charging A for B's 300 ms too would read (2.6 + 20) / 11 = 2.05.
    let a_cores = cores(&rt, "a");
    assert!(
        near(a_cores, (2.6 * 850.0 + 20_000.0) / 11_000.0),
        "{a_cores:?}"
    );
    assert_eq!(cores(&rt, "b"), None);
}

#[test]
fn incarnations_of_one_root_share_one_share_and_the_survivor_keeps_it() {
    let rt = Runtime::new("ac-same");
    let mut rig = Rig::new(Src::Tree, 4.0, 0.0);
    let (mut old, mut x) = (rig.admit(), rig.admit());
    rig.register(&old, &rt, config("w"));
    rig.register(&x, &rt, config("x"));
    edit(&mut old, rig.now(), 2);
    edit(&mut x, rig.now(), 1);
    rig.round();
    // The replacement joins the live pool: one share for both.
    let mut new = rig.admit();
    rig.register(&new, &rt, config("w"));
    edit(&mut new, rig.now(), 1);
    rig.round();
    assert_eq!(rig.weighed(), vec![("w".into(), 3), ("x".into(), 1)]);
    rig.refresh();
    assert_eq!((cores(&rt, "w"), cores(&rt, "x")), (Some(3.0), Some(1.0)));
    // The old incarnation drops mid-window; the survivor keeps the share.
    rig.advance(300);
    rig.set(Some(2.0), None);
    drop(old);
    rig.round();
    assert_eq!(rig.weighed(), vec![("w".into(), 1), ("x".into(), 1)]);
    rig.advance(700);
    rig.round();
    rig.refresh();
    // 4 cores for 300 ms then 2 for 10.7 s, split 3:1 then 1:1. The two
    // marks sum to the clone's (2.6 + 20) / 11, not more.
    let (w, xc) = (cores(&rt, "w").unwrap(), cores(&rt, "x").unwrap());
    assert!(near(Some(w), (2.6 * 575.0 + 10_000.0) / 11_000.0), "{w}");
    assert!(near(Some(xc), (2.6 * 425.0 + 10_000.0) / 11_000.0), "{xc}");
    assert!((w + xc - (2_600.0 + 20_000.0) / 11_000.0).abs() <= 0.01);
    // The last incarnations go: no share left, and no more samples.
    drop(new);
    drop(x);
    rig.round();
    assert!(rig.weighed().is_empty());
    let reads = rig.reads();
    for _ in 0..3 {
        rig.advance(1_000);
        rig.round();
    }
    assert_eq!(rig.reads(), reads);
}
