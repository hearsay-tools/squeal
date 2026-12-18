use super::*;
use squeal_engine::assembly::kit::Confirmation;
use std::sync::{Mutex, mpsc};

fn remaining(end: Instant) -> Duration {
    end.saturating_duration_since(Instant::now())
}

pub(super) fn poll_after_expiry(e: &mut WorktreeEngine) {
    let (release, gate) = mpsc::channel();
    let gate = Mutex::new(gate);
    let (sent, queued) = mpsc::channel();
    let end = Instant::now() + Duration::from_millis(500);
    e.kit_confirmation(move |event| match event {
        Confirmation::BeforeSend => gate.lock().unwrap().recv_timeout(remaining(end)).unwrap(),
        Confirmation::Sent => sent.send(Instant::now()).unwrap(),
        Confirmation::BeforeReceive => (),
    });
    assert_eq!(e.poll_confirm_inputs(1234, end).unwrap(), None);
    assert!(e.status().files[0].current);
    assert!(e.control().last_loss.is_none());
    release.send(()).unwrap();
    // Observe the completed send, not a Docker exit (which precedes the
    // comparison and need not even happen when consent was revoked).
    let at = queued
        .recv_timeout(remaining(end))
        .expect("reply not queued before expiry");
    assert!(at < end, "reply queued at {at:?}, deadline {end:?}");
    std::thread::sleep(remaining(end));
    assert_eq!(
        e.poll_confirm_inputs(1234, end).unwrap_err().kind(),
        std::io::ErrorKind::TimedOut
    );
}

#[test]
fn first_poll_can_observe_revocation() {
    let t = Scratch::new("immediate");
    let reg = fixture(&t);
    allow(&t, true);
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    result(&mut e, 0);
    assert!(e.control().ready && e.status().files[0].current);
    allow(&t, false);
    // Leave the worker ungated. Schedule its send before the first try_recv.
    let (sent, queued) = mpsc::channel();
    let queued = Mutex::new(queued);
    let end = Instant::now() + Duration::from_secs(5);
    e.kit_confirmation(move |event| match event {
        Confirmation::BeforeSend => (),
        Confirmation::Sent => sent.send(()).unwrap(),
        Confirmation::BeforeReceive => queued.lock().unwrap().recv_timeout(remaining(end)).unwrap(),
    });
    assert_eq!(e.poll_confirm_inputs(1234, end).unwrap(), Some(false));
    assert!(e.control().last_loss.unwrap().contains("allow-container"));
    assert!(!e.status().files[0].current);
    assert!(e.pending_pass_changed());
    e.shutdown().unwrap();
}
