//! The agent's side: waking, a blocked agent, analysis and quiet demand.
use super::*;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[test]
fn a_change_between_poll_and_wait_is_never_missed() {
    let (capacity, mut ex) = hosted(2);
    let mut a = capacity.register().unwrap();
    assert!(!ex.wait(Duration::ZERO), "nothing to do yet");
    let mut turn = a.turn(0);
    assert!(turn.offer(ask(Kind::Backlog, 1, 1)).unwrap().wait);
    turn.finish(None);
    ex.poll(1);
    // The owner records work after the poll, before the agent sleeps.
    a.expect_backlog(4);
    let started = Instant::now();
    assert!(ex.wait(Duration::from_secs(30)));
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(
        ex.poll(2),
        vec![Notice::Quiet {
            root: a.root(),
            files: 4
        }]
    );
}

#[test]
fn a_sleeping_agent_wakes_on_demand_and_a_busy_one_never_blocks_the_owner() {
    let (capacity, mut ex) = hosted(2);
    let (tx, rx) = mpsc::channel();
    let agent = std::thread::spawn(move || {
        let woke = ex.wait(Duration::from_secs(30));
        let notices = ex.poll(0);
        tx.send((woke, notices)).unwrap();
        // The agent now "does I/O" for a long time, holding no lock.
        std::thread::sleep(Duration::from_millis(300));
        ex
    });
    let mut a = capacity.register().unwrap();
    let mut turn = a.turn(0);
    assert!(turn.offer(ask(Kind::Backlog, 1, 1)).unwrap().wait);
    turn.finish(None);
    let (woke, notices) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(woke);
    assert!(matches!(notices[..], [Notice::Demand { .. }]));
    // While the agent is busy the owner keeps stepping without waiting.
    let started = Instant::now();
    for now in (25..=1_000).step_by(25) {
        let mut turn = a.turn(now);
        assert!(turn.offer(ask(Kind::Backlog, 1, 1)).unwrap().wait);
        turn.finish(None);
    }
    assert!(
        started.elapsed() < Duration::from_millis(250),
        "{:?}",
        started.elapsed()
    );
    let ex = agent.join().unwrap();
    assert_eq!(ex.stats().generations, 1);
}

#[test]
fn rooted_analysis_needs_a_stage_and_never_jumps_an_engine_waiter() {
    let (capacity, mut ex) = hosted(2);
    let mut a = capacity.register().unwrap();
    let root = a.root();
    let lint = a.analysis();
    assert!(
        capacity.try_backlog(0).is_err(),
        "no rootless bypass of the host"
    );
    assert!(lint.try_backlog(0).is_err());
    let (_, generation, purpose, asked) = demand(&mut ex, 1);
    assert_eq!(purpose, Purpose::Analysis);
    assert_eq!(
        (asked.want, asked.least, asked.kind, asked.lane),
        (1, 1, host::Kind::Backlog, host::Lane::Slow)
    );
    assert_eq!(ex.staged(2, root, generation, 40, 1), Reply::Installed);
    let permit = lint.try_backlog(3).unwrap();
    assert_eq!(
        ex.poll(4),
        vec![Notice::Claimed {
            root,
            generation,
            token: 40
        }]
    );
    drop(permit);
    assert_eq!(ex.poll(5), vec![Notice::Release { root, token: 40 }]);
    // An engine waiter keeps its turn: analysis takes nothing and asks nothing.
    let mut b = capacity.register().unwrap();
    let mut turn = b.turn(6);
    assert!(turn.offer(ask(Kind::Backlog, 1, 1)).unwrap().wait);
    turn.finish(None);
    ex.poll(7);
    assert!(lint.try_backlog(8).is_err());
    assert!(
        ex.poll(9)
            .iter()
            .all(|n| !matches!(n, Notice::Demand { root: r, .. } if *r == root))
    );
    // A rooted edit states its CPU on its root; ending it does too.
    let edit = lint.running_edit();
    assert_eq!(ex.poll(10), vec![Notice::Running { root, workers: 1 }]);
    drop(edit);
    assert_eq!(ex.poll(11), vec![Notice::Running { root, workers: 0 }]);
    let _ = &mut a;
}
