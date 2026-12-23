//! Quiet demand every 5 s, active marks every 10 s, and the executing
//! weights the CPU split reads (unleased plus claimed, never a stage).

use squeal_daemon::host_pool::agent::{QUIET_MS, REFRESH_MS};
use squeal_scheduler::{Allocation, Kind};

use crate::common::Runtime;
use crate::rig::*;

#[test]
fn quiet_demand_is_rewritten_every_five_seconds_and_cancelled_at_zero() {
    let rt = Runtime::new("ag-quiet");
    let mut rig = Rig::new(4);
    let a = rig.admit();
    rig.register(&a, &rt, config("a", 4));
    a.expect_backlog(3);
    let round = rig.round();
    assert_eq!(mark(&rt, "a").unwrap().0, 3);
    let writes = rig.agent.io().mark_writes;
    assert_eq!(round.next, Some(round.now + QUIET_MS));
    rig.advance(QUIET_MS - 1);
    rig.round();
    assert_eq!(rig.agent.io().mark_writes, writes, "not yet");
    rig.advance(1);
    let round = rig.round();
    assert_eq!(
        rig.agent.io().mark_writes,
        writes + 1,
        "the unchanged count again"
    );
    assert_eq!(round.next, Some(round.now + QUIET_MS));
    // Owners stating the same count wake nobody and cost nothing.
    a.expect_backlog(3);
    assert!(!rig.agent.wait(std::time::Duration::ZERO));
    a.expect_backlog(0);
    let round = rig.round();
    assert!(mark(&rt, "a").is_none(), "quiet cancelled");
    assert_eq!(round.next, None);
}

#[test]
fn an_active_mark_is_restated_every_ten_seconds_while_it_ticks() {
    let rt = Runtime::new("ag-refresh");
    let mut rig = Rig::new(4);
    let mut a = rig.admit();
    rig.register(&a, &rt, config("a", 4));
    offer(&mut a, rig.now(), backlog(2));
    rig.round();
    launch(&mut a, rig.now(), backlog(2), 2).unwrap();
    let round = rig.round();
    assert_eq!(round.next, Some(round.now + REFRESH_MS));
    let writes = rig.agent.io().mark_writes;
    // No owner call for 30 s: the mark stays fresh for peers.
    for _ in 0..3 {
        rig.advance(REFRESH_MS);
        rig.round();
    }
    assert_eq!(rig.agent.counts().refreshes, 3);
    assert_eq!(rig.agent.io().mark_writes, writes + 3);
    ack(&mut a, rig.now());
    let round = rig.round();
    assert_eq!(round.next, None, "nothing ticks after the ack");
}

#[test]
fn executing_weights_count_unleased_and_claimed_work_but_never_a_stage() {
    let rt = Runtime::new("ag-weights");
    let mut rig = Rig::new(8);
    let (mut a, mut b, mut c) = (rig.admit(), rig.admit(), rig.admit());
    rig.register(&a, &rt, config("a", 4));
    rig.register(&b, &rt, config("b", 4));
    rig.register(&c, &rt, config("c", 4));
    // a: an edit runs unleased on two files.
    let edit = tier(Kind::Edit, Allocation::Unleased, 2);
    a.turn(rig.now()).finish(Some(&edit));
    // b: a claimed lease of one. c: an unclaimed stage of one.
    offer(&mut b, rig.now(), backlog(1));
    offer(&mut c, rig.now(), backlog(1));
    rig.round();
    launch(&mut b, rig.now(), backlog(1), 1).unwrap();
    rig.round();
    let weights: Vec<(String, usize)> = (rig.agent.weights().into_iter())
        .map(|w| (w.id, w.workers))
        .collect();
    assert_eq!(weights, vec![("a".into(), 2), ("b".into(), 1)]);
    assert!(rig.agent.weights().iter().all(|w| w.dir == rt.pool()));
    // The edit is acknowledged: its weight goes in the next round.
    ack(&mut a, rig.now());
    rig.round();
    let ids: Vec<String> = rig.agent.weights().into_iter().map(|w| w.id).collect();
    assert_eq!(ids, vec!["b".to_string()]);
    let _ = &mut c;
}
