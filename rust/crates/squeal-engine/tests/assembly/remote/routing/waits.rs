//! 032-1261. A run on another machine takes minutes, and its worktree has
//! nothing to do meanwhile. The end of the run tells.
use super::*;
use std::{
    sync::{Arc, mpsc},
    time::Instant,
};

/// Steps as the daemon does: again when the engine asks for it, after 25 ms at
/// the latest, or when something rings. How many steps until `done`.
fn steps(
    e: &mut WorktreeEngine,
    rung: &mpsc::Receiver<()>,
    start: Instant,
    mut done: impl FnMut() -> bool,
) -> usize {
    let mut steps = 0;
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(20));
        let now = start.elapsed().as_millis() as u64;
        let next = e.step(now, 1000 + now as i64).unwrap();
        steps += 1;
        if let Some((token, _)) = e.pending() {
            e.ack(token).unwrap();
        }
        let now = start.elapsed().as_millis() as u64;
        let _ = rung.recv_timeout(Duration::from_millis(next.saturating_sub(now).min(25)));
        while rung.try_recv().is_ok() {}
    }
    steps
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_run_there_is_waited_for_and_its_end_rings() {
    let t = Scratch::new("waits");
    let held = t.0.join("hold-run-a.test.mjs");
    fs::write(&held, "").unwrap();
    let (ring, rung) = mpsc::channel();
    let ring = std::sync::Mutex::new(ring);
    let mut reg = t.reg();
    reg.ring = Arc::new(move || _ = ring.lock().unwrap().send(()));
    let mut e = configured(&t, lane("box", "not-run"), single(), None, reg);
    e.wake_remote(true).unwrap();
    let start = Instant::now();
    let calls = || fs::read_to_string(t.0.join("calls")).unwrap_or_default();
    steps(&mut e, &rung, start, || {
        calls().contains(" open a.test.mjs")
    });
    // What the start of the run still had to do.
    let from = Instant::now();
    steps(&mut e, &rung, start, || {
        from.elapsed() > Duration::from_millis(300)
    });

    let from = Instant::now();
    let taken = steps(&mut e, &rung, start, || {
        from.elapsed() > Duration::from_secs(1)
    });
    assert!(taken <= 50, "{taken} steps in a second");

    fs::remove_file(held).unwrap();
    // Nobody steps here: only the end of the run can ring.
    assert!(rung.recv_timeout(Duration::from_secs(20)).is_ok());
    e.shutdown().unwrap();
}
