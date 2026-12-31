//! 032-1285. A run on another machine takes minutes, and its worktree has
//! nothing to do meanwhile. The end of the run tells.
use super::*;
use std::{
    sync::{Arc, mpsc},
    time::Instant,
};

/// Steps as the daemon does: again when the engine asks for it, after 25 ms at
/// the latest, or when something rings. How many steps until `done`, and how
/// many milliseconds the engine asked to wait in all.
fn steps(
    e: &mut WorktreeEngine,
    rung: &mpsc::Receiver<()>,
    start: Instant,
    mut done: impl FnMut(&mut WorktreeEngine) -> bool,
) -> (usize, u64) {
    let (mut steps, mut asked) = (0, 0);
    while !done(e) {
        assert!(start.elapsed() < Duration::from_secs(20));
        let now = start.elapsed().as_millis() as u64;
        let next = e.step(now, 1000 + now as i64).unwrap();
        steps += 1;
        if let Some((token, _)) = e.pending() {
            e.ack(token).unwrap();
        }
        let now = start.elapsed().as_millis() as u64;
        let wait = next.saturating_sub(now).min(25);
        asked += wait;
        let _ = rung.recv_timeout(Duration::from_millis(wait));
        while rung.try_recv().is_ok() {}
    }
    (steps, asked)
}

fn rings(t: &Scratch, peer: Value) -> (WorktreeEngine, mpsc::Receiver<()>) {
    let (ring, rung) = mpsc::channel();
    let ring = std::sync::Mutex::new(ring);
    let mut reg = t.reg();
    reg.ring = Arc::new(move || _ = ring.lock().unwrap().send(()));
    let e = configured(t, lane("box", "not-run"), peer, None, reg);
    e.wake_remote(true).unwrap();
    (e, rung)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_run_there_is_waited_for_and_its_end_rings() {
    let t = Scratch::new("waits");
    let held = t.0.join("hold-run-a.test.mjs");
    fs::write(&held, "").unwrap();
    let (mut e, rung) = rings(&t, single());
    let start = Instant::now();
    let calls = || fs::read_to_string(t.0.join("calls")).unwrap_or_default();
    steps(&mut e, &rung, start, |_| {
        calls().contains(" open a.test.mjs")
    });
    // What the start of the run still had to do.
    let from = Instant::now();
    steps(&mut e, &rung, start, |_| {
        from.elapsed() > Duration::from_millis(300)
    });

    let from = Instant::now();
    let (taken, _) = steps(&mut e, &rung, start, |_| {
        from.elapsed() > Duration::from_secs(1)
    });
    assert!(taken <= 50, "{taken} steps in a second");

    fs::remove_file(held).unwrap();
    // Nobody steps here: only the end of the run can ring.
    assert!(rung.recv_timeout(Duration::from_secs(20)).is_ok());
    e.shutdown().unwrap();
}

/// 032-1297: a step takes 64 events of a run. Its result waits for the last
/// one, so the engine goes on at once while there are more.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_events_of_a_pass_there_are_taken_without_a_pause() {
    let t = Scratch::new("flood");
    t.write("squeal.config.json",r#"{"checks":[{"name":"suite","runner":"vitest","at":"stop"}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    let held = t.0.join("hold-run-a.test.mjs");
    fs::write(&held, "").unwrap();
    let peer = object! {"files"=>array!["a.test.mjs"],"flood"=>6400};
    let (mut e, rung) = rings(&t, peer);
    let start = Instant::now();
    steps(&mut e, &rung, start, |e| e.control().ready);
    assert_eq!(e.request_groups(&["suite".into()]).unwrap(), 1);
    let calls = || fs::read_to_string(t.0.join("calls")).unwrap_or_default();
    steps(&mut e, &rung, start, |_| {
        calls().contains(" open a.test.mjs")
    });
    fs::remove_file(held).unwrap();
    let (_, asked) = steps(&mut e, &rung, start, |e| e.active_tier().is_none());
    // 100 times 25 ms before.
    assert!(asked < 1000, "waited {asked} ms");
    assert!(calls().contains(" run group:suite:vitest"));
    e.shutdown().unwrap();
}
