use super::*;
use std::{sync::atomic::Ordering, thread};

/// 032-664: the guest is slow, or the network ended without a word, while the
/// daemon stops. No call may hold the stop until its own long limit, and the
/// stop is clean: this side has ended its connection.
#[test]
fn a_silent_guest_holds_a_stopping_daemon_only_briefly() {
    let mut r = Rig::new();
    let mut o = peer(&mut r, "");
    o.launch.deadlines = Deadlines::default();
    let exit = o.launch.exit.clone();
    let h = start_remote_host(o).unwrap();
    let stop = thread::scope(|s| {
        let cancel = s.spawn(|| h.cancel_stop_id(1));
        let call = s.spawn(|| h.core_environment(&[]));
        thread::sleep(Duration::from_millis(200));
        assert!(!cancel.is_finished() && !call.is_finished());
        let stop = Instant::now();
        exit.store(true, Ordering::Release);
        assert!(matches!(cancel.join().unwrap(), Err(Error::Lost { .. })));
        assert!(call.join().unwrap().is_err());
        stop
    });
    assert_eq!(h.close(), Ok(()));
    let took = stop.elapsed();
    assert!(took >= Duration::from_secs(3), "{took:?}");
    assert!(took < Duration::from_secs(5), "{took:?}");
}

/// The commands before the session have no work there worth waiting for.
#[test]
fn a_stop_ends_a_connection_that_is_still_being_made() {
    let mut r = Rig::new();
    let mut o = peer(&mut r, "");
    r.script("exec sleep 30");
    o.launch.target = r.ssh.clone();
    o.launch.deadlines = Deadlines::default();
    let exit = o.launch.exit.clone();
    let connecting = thread::spawn(move || start_remote_host(o).map(|_| ()));
    thread::sleep(Duration::from_millis(200));
    assert!(!connecting.is_finished());
    let stop = Instant::now();
    exit.store(true, Ordering::Release);
    assert!(connecting.join().unwrap().is_err());
    assert!(stop.elapsed() < Duration::from_secs(2));
}
