use super::*;
use std::{os::fd::AsFd, sync::mpsc, thread};

const LONG: Duration = Duration::from_secs(20);
const SHORT: Duration = Duration::from_millis(1);

#[test]
fn a_ring_before_the_sleep_ends_it_and_counts_once() {
    let (bell, sleeper) = Bell::new().unwrap();
    bell.ring();
    assert!(sleeper.sleep(&[], LONG, || false).unwrap());
    assert!(sleeper.rang());
    assert!(!sleeper.rang());
    assert!(!sleeper.sleep(&[], SHORT, || false).unwrap());
}

/// The gap between "nothing to do" and the sleep. `ready` runs in it, after
/// the owner has said that it sleeps.
#[test]
fn a_change_in_the_gap_ends_the_sleep() {
    let (bell, sleeper) = Bell::new().unwrap();
    let ring = || {
        bell.ring();
        false
    };
    assert!(sleeper.sleep(&[], LONG, ring).unwrap());
    sleeper.rang();
    // A request that arrives right after the mailbox was found empty.
    let knock = || {
        bell.knock();
        false
    };
    assert!(sleeper.sleep(&[], LONG, knock).unwrap());
    // One that was in the mailbox before.
    assert!(sleeper.sleep(&[], LONG, || true).unwrap());
    // Nothing of it is left for the next sleep.
    assert!(!sleeper.sleep(&[], SHORT, || false).unwrap());
}

#[test]
fn a_knock_while_awake_writes_nothing() {
    let (bell, sleeper) = Bell::new().unwrap();
    for _ in 0..100 {
        bell.knock();
    }
    assert!(!sleeper.rang());
    let left = (&sleeper.end).read(&mut [0; 8]);
    assert_eq!(left.unwrap_err().kind(), io::ErrorKind::WouldBlock);
}

/// Each message is sent when the one before it was taken, so it meets the
/// receiver anywhere between its last look and its sleep.
#[test]
fn no_message_of_many_waits_for_the_end_of_the_sleep() {
    let (bell, sleeper) = Bell::new().unwrap();
    let (tx, rx) = mpsc::channel();
    let (taken, next) = mpsc::channel();
    let sender = thread::spawn(move || {
        for n in 0..20_000 {
            tx.send(n).unwrap();
            bell.knock();
            next.recv().unwrap();
            if n % 7 == 0 {
                thread::yield_now();
            }
        }
    });
    for n in 0..20_000 {
        let mut mail = None;
        let changed = sleeper.sleep(&[], LONG, || {
            mail = rx.try_recv().ok();
            mail.is_some()
        });
        assert!(changed.unwrap(), "message {n} was only found by the timer");
        // A late byte of the message before can end the sleep too.
        let mail = mail.unwrap_or_else(|| rx.recv().unwrap());
        assert_eq!(mail, n);
        taken.send(()).unwrap();
    }
    sender.join().unwrap();
}

#[test]
fn input_and_the_end_of_another_descriptor_end_the_sleep() {
    let (_bell, sleeper) = Bell::new().unwrap();
    let (ours, theirs) = UnixStream::pair().unwrap();
    assert!(!sleeper.sleep(&[ours.as_fd()], SHORT, || false).unwrap());
    drop(theirs);
    assert!(sleeper.sleep(&[ours.as_fd()], LONG, || false).unwrap());
}
