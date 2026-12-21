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

// The 0 grant `this_process_proc_source_drives_the_agent` once saw (Node
// 22.19 joined run, 2026-12-21) is unexplained. It was not the host gate:
// alone in its directory, a backlog look the gate refuses is floored to one
// (`Pool::gated`, 021 D18). The three tests below separate a legal refusal
// from a lapse, and the real `/proc` source from host load.

/// A legal refusal: a background tier at the ceiling (12 busy host cores
/// of 16 CPUs' 12), beside an older mark that holds background permits (no
/// floor), looks and is refused: one
/// `Busy` look, no stage, the mark stating the wait. When the host drops,
/// the 2 s recheck grants it. Injected load on the fake meter.
#[test]
fn a_backlog_at_the_ceiling_is_a_gate_refusal_until_the_host_drops() {
    use squeal_daemon::host_pool::agent::{RECHECK_MS, Standing};
    use squeal_presence::host::pool::{PoolMark, write_mark};

    let rt = Runtime::new("ac-refusal");
    let mut rig = Rig::new(Src::Both, 0.0, 12.0);
    // An edit runs before the registration reaches the agent, so the
    // registration activates the pool and its host window at once.
    let mut a = rig.admit();
    edit(&mut a, rig.now(), 1);
    rig.round();
    rig.register(&a, &rt, config("a"));
    rig.advance(1_100);
    // An older mark: no `background`, so its grant counts as background.
    let older = PoolMark {
        id: "older".into(),
        want: 1,
        grant: 1,
        since: None,
        project: None,
        slow: false,
        least: None,
        cores: Some(0.0),
        background: None,
        exec: None,
    };
    write_mark(&rt.pool(), &older).unwrap();
    // The ask comes from a second registration of the same worktree id
    // (one pool), as `demand` asks; `a` keeps its edit running, `b` asks.
    let mut b = rig.admit();
    assert_eq!(rig.register(&b, &rt, config("a")), Standing::Served);
    offer(&mut b, rig.now(), backlog(2));
    rig.round();
    let c = rig.agent.counts();
    assert_eq!(
        (c.looks, c.busy, c.staged, c.stale_stages),
        (1, 1, 0, 0),
        "{c:?}"
    );
    let refused = rig.now();
    assert_eq!(launch(&mut b, rig.now(), backlog(2), None), 0, "12 of 12");
    let mark = crate::common::mark_json(&rt, "a").expect("the wait is stated");
    assert_eq!(
        (mark["want"].as_i64(), mark["grant"].as_i64()),
        (Some(2), Some(0))
    );

    rig.set(Some(0.0), Some(4.0));
    let mut next = Some(rig.now());
    let mut got = 0;
    while got == 0 && rig.now() <= refused + RECHECK_MS + 500 {
        rig.advance(25);
        if rig.agent.wait(Duration::ZERO) || next.is_some_and(|n| n <= rig.now()) {
            next = rig.round().next;
        }
        got = launch(&mut b, rig.now(), backlog(2), None);
    }
    let c = rig.agent.counts();
    assert_eq!(got, 2, "12 less 4, at the recheck: {c:?}");
    assert!(rig.now() >= refused + RECHECK_MS, "not before the recheck");
    assert_eq!((c.busy, c.staged, c.stale_stages), (1, 1, 0), "{c:?}");
}

/// A lapse after the look: the owner's interest ends while the look's I/O
/// runs, so the stage is stale and released, and the owner's launch gets 0
/// with no refusal at all. The monotonic clock moves inside the driver's
/// wall-clock read, which the look makes.
#[test]
fn a_stage_that_outlives_the_owners_interest_is_released_not_refused() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    use squeal_daemon::host_pool::HostPools;
    use squeal_daemon::host_pool::agent::Agent;
    use squeal_scheduler::Kind;
    use squeal_scheduler::capacity::Capacity;

    let rt = Runtime::new("ac-lapse");
    let (capacity, exchange) = Capacity::with_host(16.try_into().unwrap(), 16.try_into().unwrap());
    let mono = Arc::new(AtomicU64::new(1_000));
    let armed = Arc::new(AtomicBool::new(false));
    let (m, arm) = (mono.clone(), armed.clone());
    let wall = move || {
        if arm.swap(false, Ordering::SeqCst) {
            m.fetch_add(300, Ordering::SeqCst);
        }
        crate::common::wall_ms()
    };
    let pools = HostPools::new(crate::common::uid(), std::process::id(), Box::new(wall));
    let m = mono.clone();
    let mut agent = Agent::new(exchange, pools, Box::new(move || m.load(Ordering::SeqCst)));
    let now = || mono.load(Ordering::SeqCst);
    let mut a = capacity.register().unwrap();
    agent.register(a.root(), crate::common::worktree(&rt, config("a")));
    agent.round();
    let batch = ask(Kind::Batch, 2, 1);
    assert!(offer(&mut a, now(), batch).unwrap().wait);
    armed.store(true, Ordering::SeqCst);
    agent.round();
    assert!(
        !armed.load(Ordering::SeqCst),
        "the look read the wall clock"
    );
    let c = agent.counts();
    assert_eq!(
        (c.looks, c.staged, c.stale_stages, c.busy),
        (1, 1, 1, 0),
        "{c:?}"
    );
    assert_eq!(launch(&mut a, now(), batch, None), 0, "lapsed, not refused");
    assert!(
        crate::common::busy_elsewhere(&rt, &[0, 1]).is_empty(),
        "released"
    );
}

/// The real `/proc` source on Linux, apart from host load: a checkpoint
/// look never reads the host, and with 15 slots and no other grant it takes
/// both permits while the grants are under half the slots. The owners and
/// the agent use a controlled clock; the source keeps its own real clock
/// and the test waits real time for its window.
#[cfg(target_os = "linux")]
#[test]
fn this_process_proc_source_drives_the_agent() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    use squeal_daemon::host_pool::HostPools;
    use squeal_daemon::host_pool::agent::Agent;
    use squeal_daemon::host_pool::cpu::{CloneSplit, ProcClone};
    use squeal_scheduler::Kind;
    use squeal_scheduler::capacity::Capacity;

    let rt = Runtime::new("ac-proc");
    let (capacity, exchange) = Capacity::with_host(16.try_into().unwrap(), 16.try_into().unwrap());
    let mono = Arc::new(AtomicU64::new(1_000));
    let source = ProcClone::this_process().expect("a Linux /proc tree");
    let m = mono.clone();
    let split = CloneSplit::new(
        Some(Box::new(source)),
        Box::new(move || m.load(Ordering::SeqCst) as f64),
    );
    let pools = HostPools::new(
        crate::common::uid(),
        std::process::id(),
        Box::new(crate::common::wall_ms),
    );
    let m = mono.clone();
    let mut agent = Agent::with_cpu(
        exchange,
        pools,
        Box::new(move || m.load(Ordering::SeqCst)),
        split,
    );
    let now = || mono.load(Ordering::SeqCst);
    let mut a = capacity.register().unwrap();
    agent.register(a.root(), crate::common::worktree(&rt, config("a")));
    agent.round();
    let before = agent.cpu_samples().unwrap();
    std::thread::sleep(Duration::from_millis(1_100));
    mono.fetch_add(1_100, std::sync::atomic::Ordering::SeqCst);
    let batch = ask(Kind::Batch, 2, 1);
    offer(&mut a, now(), batch);
    agent.round();
    assert!(agent.cpu_samples().unwrap() > before, "sampled again");
    let c = agent.counts();
    assert_eq!(
        (c.looks, c.staged, c.busy, c.stale_stages, c.failed),
        (1, 1, 0, 0, 0),
        "{c:?}"
    );
    assert_eq!(launch(&mut a, now(), batch, None), 2, "{c:?}");
    agent.round();
    assert_eq!(crate::common::busy_elsewhere(&rt, &[0, 1]), [0, 1]);
    let c = cores(&rt, "a");
    assert!(c.is_some_and(|c| c.is_finite() && c >= 0.0), "{c:?}");
    ack(&mut a, now());
    agent.round();
    assert!(crate::common::busy_elsewhere(&rt, &[0, 1]).is_empty());
}
