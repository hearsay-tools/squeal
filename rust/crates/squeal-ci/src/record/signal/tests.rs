use super::*;
use std::{os::unix::process::ExitStatusExt, process::Command};

fn queue_signal(guard: &ForwardGuard, signal: i32) {
    pipe::forward(signal);
    // Force the pending ordering independently of scheduler timing.
    let start = std::time::Instant::now();
    loop {
        {
            let state = STATE.lock().unwrap();
            let Slot::Pending(queue) = &state.slots[&guard.0] else {
                panic!()
            };
            if !queue.is_empty() {
                assert_eq!(queue, &[signal]);
                break;
            }
        }
        assert!(start.elapsed().as_secs() < 5);
        std::thread::yield_now();
    }
}

#[test]
fn pending_handoff() {
    let failed = ForwardGuard::reserve().unwrap();
    queue_signal(&failed, libc::SIGTERM);
    assert!(Command::new("/no/such/ci/command").spawn().is_err());
    drop(failed);

    let active = ForwardGuard::reserve().unwrap();
    queue_signal(&active, libc::SIGHUP);
    let retiring = ForwardGuard::reserve().unwrap();
    let mut quick = Command::new("true").spawn().unwrap();
    retiring.publish(quick.id());
    assert!(retiring.wait(&mut quick).unwrap().success());
    let mut child = Command::new("sleep").arg("1").spawn().unwrap();
    active.publish(child.id());
    assert_eq!(
        active.wait(&mut child).unwrap().signal(),
        Some(libc::SIGHUP)
    );
}

#[test]
fn delayed_bytes_reach_only_overlapping_reservations() {
    let mut state = ForwardState::new();
    // Slot 2 failed before the pump took the mutex. Slot 1 outlives it.
    state.slots.insert(1, Slot::Pending(vec![]));
    state.slots.insert(3, Slot::Pending(vec![]));
    state.receive(&[0, 0, libc::SIGTERM as u8, 0, libc::SIGINT as u8]);
    let queued = |id| match &state.slots[&id] {
        Slot::Pending(signals) => signals,
        _ => panic!(),
    };
    assert_eq!(queued(1), &[libc::SIGTERM, libc::SIGINT]);
    assert_eq!(queued(3), &[libc::SIGINT]);
}

#[test]
fn restores_default_and_ignored_dispositions() {
    // Change the process-wide dispositions only in a dedicated test process.
    if std::env::var_os("SQUEAL_TEST_DISPOSITIONS").is_none() {
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "record::signal::tests::restores_default_and_ignored_dispositions",
            ])
            .env("SQUEAL_TEST_DISPOSITIONS", "yes")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
        return;
    }
    for original in [libc::SIG_DFL, libc::SIG_IGN] {
        for sig in SIGNALS {
            // SAFETY: standard dispositions on the three catchable signals.
            assert_ne!(unsafe { libc::signal(sig, original) }, libc::SIG_ERR);
        }
        let check = || {
            for sig in SIGNALS {
                let mut action = std::mem::MaybeUninit::<libc::sigaction>::uninit();
                // SAFETY: a null new action only queries; success initializes action.
                unsafe {
                    assert_eq!(
                        libc::sigaction(sig, std::ptr::null(), action.as_mut_ptr()),
                        0
                    );
                    assert_eq!(action.assume_init().sa_sigaction, original);
                }
            }
        };
        let guard = ForwardGuard::reserve().unwrap();
        let mut child = Command::new("true").spawn().unwrap();
        guard.publish(child.id());
        assert!(guard.wait(&mut child).unwrap().success());
        check();
        let failed = ForwardGuard::reserve().unwrap();
        assert!(Command::new("/no/such/ci/command").spawn().is_err());
        drop(failed);
        check();
    }
}
