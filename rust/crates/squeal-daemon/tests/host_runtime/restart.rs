//! Row 032-556: a pool thread that dies. The clone works on inside its own
//! limits, keeps the permits of what runs, and gets a new thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

use squeal_daemon::host_pool::runtime::{CpuSource, Platform, wall_ms};
use squeal_daemon::host_pool::thread::{Health, Submitted};
use squeal_scheduler::{Allocation, Kind};

use crate::common::{Runtime, busy_elsewhere};
use crate::rig::{ack, ask, config};
use crate::started::Started;

/// A runtime whose thread panics at its next look while `fault` is set.
fn fragile(fault: &Arc<AtomicBool>, pause: u64) -> Started {
    let armed = fault.clone();
    let platform = Platform {
        cpu: CpuSource::Absent,
        wall: Arc::new(move || {
            assert!(!armed.load(Relaxed), "injected");
            wall_ms()
        }),
        ..Platform::current()
    };
    Started::on(16, platform, Duration::from_millis(pause))
}

fn failed(s: &Started) -> bool {
    matches!(s.x().health(), Health::Failed(why) if why.contains("injected"))
}

/// As the daemon's tick: looks after the thread until `done`.
fn tended(s: &Started, ms: u64, mut done: impl FnMut() -> bool) -> bool {
    s.until(ms, |x| {
        x.tend();
        done()
    })
}

#[test]
fn a_dead_thread_leaves_the_clone_inside_its_limits_and_is_started_again() {
    let rt = Runtime::new("rt-again");
    let fault = Arc::new(AtomicBool::new(false));
    let mut s = fragile(&fault, 700);
    let (mut a, mut b) = (s.admit(), s.admit());
    for (x, id) in [(&a, "a"), (&b, "b")] {
        assert_eq!(s.register(x, &rt, config(id, 3)), Submitted::Queued);
    }
    let two = ask(Kind::Slow, 2, 1);
    assert!(s.launch(&mut a, two, 2, 3_000).is_some());
    fault.store(true, Relaxed);
    b.expect_backlog(1); // The thread writes a mark, and dies.
    let died = Instant::now();
    assert!(tended(&s, 3_000, || failed(&s)));
    // `a` still runs, so its two permits stay. `b` gets the third slot only.
    let ran = s.launch(&mut b, two, 2, 1_000).expect("its own limits");
    assert_eq!(ran.allocation, Allocation::Local(1));
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2]).len(), 2, "a's lease");
    // A worktree that comes now is taken, and waits for the next thread.
    let mut c = s.admit();
    assert_eq!(s.register(&c, &rt, config("c", 3)), Submitted::Queued);
    fault.store(false, Relaxed);
    std::thread::sleep(Duration::from_millis(800));
    s.x().tend();
    assert_eq!(s.x().state().restarts, 0, "never while a permit is in use");
    ack(&mut a, s.now());
    assert!(tended(&s, 2_000, || busy_elsewhere(&rt, &[0, 1, 2]).is_empty()));
    assert!(tended(&s, 2_000, || s.x().state().restarts == 1));
    assert!(died.elapsed() >= Duration::from_millis(700));
    // The new thread serves all three, with real permits again.
    let registered = || s.x().snapshot().counts.registrations;
    assert!(tended(&s, 2_000, || registered() == 3));
    ack(&mut b, s.now());
    let ran = s.launch(&mut c, two, 2, 3_000).expect("served");
    assert_eq!(ran.allocation, Allocation::Local(2));
    assert_eq!(busy_elsewhere(&rt, &[0, 1, 2]).len(), 2, "c's lease");
    drop((a, b, c));
    assert_eq!(s.finish(2_000), Ok(Health::Ended));
}

#[test]
fn a_thread_that_dies_at_every_start_is_tried_less_and_less_often() {
    let rt = Runtime::new("rt-always");
    let fault = Arc::new(AtomicBool::new(true));
    let mut s = fragile(&fault, 100);
    let mut a = s.admit();
    assert_eq!(s.register(&a, &rt, config("a", 3)), Submitted::Queued);
    let until = Instant::now() + Duration::from_millis(1_300);
    let (mut most, mut runs) = (0, 0);
    while Instant::now() < until {
        s.x().tend();
        let now = s.now();
        if let Some(ran) = crate::rig::launch(&mut a, now, ask(Kind::Backlog, 9, 1), 9) {
            let Allocation::Local(n) = ran.allocation else {
                panic!("{ran:?}")
            };
            (most, runs) = (most.max(n), runs + 1);
            ack(&mut a, s.now());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(most, 3, "never more than hostSlots");
    assert!(runs > 20, "background tests go on: {runs}");
    // After 100, 200 and 400 ms; the fourth pause is 800 ms.
    let tries = s.x().state().restarts;
    assert!((2..=3).contains(&tries), "{tries}");
    drop(a);
    assert!(matches!(s.finish(2_000), Ok(Health::Failed(_))));
}
