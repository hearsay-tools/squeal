//! When the split reads its source: once per round before any driver read,
//! never per root or on a timer of its own; a long idle gap before a
//! registration never stands for the current host; failed reads keep the
//! last measurement; and the real `/proc` source on Linux.

use std::time::Duration;

use crate::common::{Runtime, hold_elsewhere};
use crate::rig::*;

#[test]
fn one_sample_a_round_however_many_roots_and_25ms_offers() {
    let rt = Runtime::new("ac-bound");
    let mut rig = Rig::new(Src::Both, 4.0, 4.0);
    // Another process holds every permit: every look is refused.
    let holder = hold_elsewhere(&rt, &(0..15).collect::<Vec<_>>());
    let mut roots: Vec<_> = (0..4).map(|_| rig.admit()).collect();
    for (i, a) in roots.iter_mut().enumerate() {
        rig.register(a, &rt, config(&format!("r{i}")));
    }
    let reads = rig.reads();
    let start = rig.now();
    let mut next = Some(start);
    while rig.now() <= start + 4_000 {
        for a in &mut roots {
            let refused = offer(a, rig.now(), backlog(2));
            assert!(refused.is_none_or(|g| g.workers == 0), "{refused:?}");
        }
        if rig.agent.wait(Duration::ZERO) || next.is_some_and(|n| n <= rig.now()) {
            next = rig.round().next;
        }
        rig.advance(25);
    }
    let (rounds, looks) = (rig.agent.counts().rounds, rig.agent.counts().looks);
    let samples = rig.reads() - reads;
    eprintln!("4 s, 4 roots, 25 ms offers: rounds {rounds}, looks {looks}, samples {samples}");
    assert!(looks >= 8, "every root looked and rechecked: {looks}");
    assert!(samples <= rounds, "never more than one a round");
    assert!(
        samples <= 4_000 / 500 + 1,
        "the 500 ms gap bounds them: {samples}"
    );
    assert_eq!(rig.agent.cpu_samples(), Some(rig.reads()));
    holder.kill();
}

#[test]
fn no_wake_is_added_for_sampling() {
    let rt = Runtime::new("ac-idle");
    let mut rig = Rig::new(Src::Both, 1.0, 1.0);
    let a = rig.admit();
    rig.register(&a, &rt, config("a"));
    let round = rig.round();
    assert_eq!(round.next, None, "a live share alone asks for no round");
    let reads = rig.reads();
    rig.advance(60_000);
    assert!(!rig.agent.wait(Duration::ZERO));
    assert_eq!(rig.reads(), reads);
}

#[test]
fn a_long_idle_gap_before_a_registration_is_not_read_as_an_idle_host() {
    let rt = Runtime::new("ac-gap");
    // The clone's split was made two minutes ago, with an idle host, and
    // has had nothing to sample since.
    let mut rig = Rig::new(Src::Both, 0.0, 0.0);
    rig.advance(118_000);
    // The host has been busy with 10 cores for the last 2 s.
    rig.set(Some(2.0), Some(10.0));
    rig.advance(2_000);
    // An edit runs before the root's registration reaches the agent, so the
    // registration activates its pool at once.
    let mut a = rig.admit();
    edit(&mut a, rig.now(), 2);
    rig.round();
    rig.register(&a, &rt, config("a"));
    rig.advance(1_100);
    // The first demand after the gap: the host's last 1.1 s, not its
    // two-minute average (0.26 cores, which would grant 10).
    assert_eq!(demand(&mut rig, &rt, "a", 10), 2, "12 less 10");
}

#[test]
fn a_failed_read_keeps_the_last_measurement_and_recovers() {
    let rt = Runtime::new("ac-failed");
    let mut rig = Rig::new(Src::Tree, 4.0, 0.0);
    let (mut a, mut b) = (rig.admit(), rig.admit());
    rig.register(&a, &rt, config("a"));
    rig.register(&b, &rt, config("b"));
    edit(&mut a, rig.now(), 2);
    edit(&mut b, rig.now(), 2);
    rig.round();
    rig.refresh();
    assert_eq!((cores(&rt, "a"), cores(&rt, "b")), (Some(2.0), Some(2.0)));
    rig.set(None, None);
    rig.refresh();
    assert_eq!((cores(&rt, "a"), cores(&rt, "b")), (Some(2.0), Some(2.0)));
    rig.set(Some(6.0), None);
    rig.refresh();
    // The window spans the failure: still the last measurement.
    assert_eq!(cores(&rt, "a"), Some(2.0));
    rig.refresh();
    assert_eq!((cores(&rt, "a"), cores(&rt, "b")), (Some(3.0), Some(3.0)));
    // A's edit ends and another starts: its pool starts a new window and
    // states its workers until measured; B's window is untouched.
    ack(&mut a, rig.now());
    rig.round();
    rig.advance(1_000);
    edit(&mut a, rig.now(), 1);
    rig.round();
    assert_eq!(cores(&rt, "a"), Some(1.0), "one core per worker at first");
    assert_eq!(rig.weighed(), vec![("a".into(), 1), ("b".into(), 2)]);
}

#[cfg(target_os = "linux")]
#[test]
fn this_process_proc_source_drives_the_agent() {
    use std::sync::Arc;
    use std::time::Instant;

    use squeal_daemon::host_pool::HostPools;
    use squeal_daemon::host_pool::agent::Agent;
    use squeal_daemon::host_pool::cpu::{CloneSplit, ProcClone};
    use squeal_scheduler::capacity::Capacity;

    let rt = Runtime::new("ac-proc");
    let (capacity, exchange) = Capacity::with_host(16.try_into().unwrap(), 16.try_into().unwrap());
    let start = Arc::new(Instant::now());
    let source = ProcClone::this_process().expect("a Linux /proc tree");
    let s = start.clone();
    let split = CloneSplit::new(
        Some(Box::new(source)),
        Box::new(move || s.elapsed().as_secs_f64() * 1000.0),
    );
    let pools = HostPools::new(
        crate::common::uid(),
        std::process::id(),
        Box::new(crate::common::wall_ms),
    );
    let s = start.clone();
    let mono = Box::new(move || s.elapsed().as_millis() as u64 + 1_000);
    let mut agent = Agent::with_cpu(exchange, pools, mono, split);
    let mut a = capacity.register().unwrap();
    agent.register(a.root(), crate::common::worktree(&rt, config("a")));
    agent.round();
    let before = agent.cpu_samples().unwrap();
    std::thread::sleep(Duration::from_millis(1_100));
    let now = start.elapsed().as_millis() as u64 + 1_000;
    offer(&mut a, now, backlog(2));
    agent.round();
    assert!(agent.cpu_samples().unwrap() > before);
    let got = launch(&mut a, now, backlog(2), None);
    assert!((1..=2).contains(&got), "{got}");
    let c = cores(&rt, "a");
    assert!(c.is_some_and(|c| c.is_finite() && c >= 0.0), "{c:?}");
}
