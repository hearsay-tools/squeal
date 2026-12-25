//! 032-714: the code store's rows, read beside the first registration.
use super::held::{HOOK, session_start, told_once};
use super::*;
use crate::lifecycle::Watch;
use std::sync::mpsc;

/// The read of this service's next registration, held until told to begin.
fn watched(f: &Fixture) -> (mpsc::Sender<Scratch>, mpsc::Receiver<bool>) {
    let (begin, hold) = mpsc::channel();
    let (ended, end) = mpsc::channel();
    f.service.lifecycle.watch_beside(Watch { hold, ended });
    (begin, end)
}

#[test]
fn the_code_rows_are_read_while_the_registration_still_runs() {
    let f = Fixture::new();
    f.register();
    let (begin, ended) = watched(&f);
    let (answer, hold) = mpsc::channel();
    *f.service.lifecycle.hold.lock().unwrap() = Some(hold);
    thread::scope(|scope| {
        let first = scope.spawn(|| session_start(&f, end() - Instant::now()));
        begin.send(f.service.scratch.clone()).unwrap();
        assert!(ended.recv().unwrap());
        assert!(!first.is_finished());
        answer.send(true).unwrap();
        first.join().unwrap().unwrap();
    });
    // Only the first of a worktree: the next has the rows in memory.
    let (_begin, ended) = watched(&f);
    session_start(&f, HOOK).unwrap();
    assert_eq!(ended.try_recv(), Err(mpsc::TryRecvError::Empty));
}

#[test]
fn a_start_does_not_wait_for_a_read_that_takes_long() {
    let f = Fixture::new();
    let id = f.register();
    let (begin, ended) = watched(&f);
    session_start(&f, end() - Instant::now()).unwrap();
    told_once(&f, &id);
    assert_eq!(ended.try_recv(), Err(mpsc::TryRecvError::Empty));
    begin.send(f.service.scratch.clone()).unwrap();
    assert!(ended.recv().unwrap());
}

#[test]
fn a_start_is_told_as_ever_when_the_read_finds_no_store() {
    let f = Fixture::new();
    let id = f.register();
    let (begin, ended) = watched(&f);
    // The service keeps its own store: another write may need it meanwhile.
    let other = repo();
    let empty = Scratch::initialize(&other.path().join("repo").canonicalize().unwrap()).unwrap();
    begin.send(empty).unwrap();
    session_start(&f, end() - Instant::now()).unwrap();
    assert!(!ended.recv().unwrap());
    told_once(&f, &id);
}
