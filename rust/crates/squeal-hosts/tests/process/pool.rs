use super::group::{assert_gone, read_pid};
use super::shell;
use rustix::process::test_kill_process;
use squeal_hosts::process::group::{Signal, start_group};
use squeal_hosts::process::pool::{
    KILL_GRACE_MS, ProcessPoolOptions, ProcessPoolSlots, run_process_pool,
};
use std::cell::{Cell, RefCell};
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tempfile::tempdir;

#[test]
fn timeout_escalates_to_kill_on_the_entire_group() {
    assert_eq!(KILL_GRACE_MS, 2000);
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cmd = shell(root, "trap '' TERM; /bin/sleep 30 & echo $! > pid; wait");
    let signalled = Cell::new(None);
    let cleanup = Cell::new(0);
    let options = ProcessPoolOptions {
        timeout_ms: Some(350),
        concurrency: Some(1),
        before_signal: Some(&|_| {
            assert!(test_kill_process(read_pid(root)).is_ok());
            assert!(signalled.replace(Some(Instant::now())).is_none());
        }),
        cleanup: Some(&|_| cleanup.set(cleanup.get() + 1)),
        ..Default::default()
    };
    let report = run_process_pool(&[0, 1], &options, |_, _| start_group(&cmd));
    assert!(report.expired && !report.cancelled);
    assert_eq!(report.units.len(), 1);
    assert!(report.units[0].signalled);
    assert_eq!(report.units[0].exit.signal, Some(Signal::KILL.as_raw()));
    assert!(signalled.get().unwrap().elapsed() >= Duration::from_millis(KILL_GRACE_MS));
    assert_eq!(cleanup.get(), 1);
    assert_gone(read_pid(root));
}

#[test]
fn cancellation_sends_term_before_escalating_and_does_not_start_more() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let cmd = shell(
        root,
        "trap 'echo term > seen; exit 0' TERM; /bin/sleep 30 & echo $! > pid; wait",
    );
    let cancel = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            let pid = read_pid(root);
            assert!(test_kill_process(pid).is_ok());
            cancel.store(true, Ordering::Release);
        });
        let report = run_process_pool(
            &[0, 1],
            &ProcessPoolOptions {
                cancel: Some(&cancel),
                timeout_ms: Some(5000),
                concurrency: Some(1),
                ..Default::default()
            },
            |_, _| start_group(&cmd),
        );
        assert!(report.cancelled && !report.expired);
        assert_eq!(report.units.len(), 1);
        assert!(report.units[0].signalled);
        assert_eq!(fs::read_to_string(root.join("seen")).unwrap(), "term\n");
        assert_gone(read_pid(root));
    });
}

struct Slots(RefCell<Vec<usize>>);
impl ProcessPoolSlots for Slots {
    fn try_acquire(&self) -> Option<usize> {
        self.0.borrow_mut().pop()
    }
    fn release(&self, slot: usize) {
        self.0.borrow_mut().push(slot);
    }
}

#[test]
fn concurrency_and_shared_slots_both_bound_running_units() {
    let dir = tempdir().unwrap();
    let cmd = shell(dir.path(), "exec /bin/sleep 0.05");
    for (width, permits) in [(2, 4), (5, 2), (0, 3)] {
        let slots = Slots(RefCell::new((0..permits).collect()));
        let active = Cell::new(0);
        let peak = Cell::new(0);
        let ended = RefCell::new(Vec::new());
        let opts = ProcessPoolOptions {
            concurrency: Some(width),
            slots: Some(&slots),
            timeout_ms: Some(5000),
            ended: Some(&|unit, exit, signalled| {
                assert_eq!(exit.code, Some(0));
                assert!(!signalled);
                assert_eq!(active.get() + slots.0.borrow().len(), permits);
                ended.borrow_mut().push(*unit);
            }),
            cleanup: Some(&|unit| {
                assert!(ended.borrow().contains(unit));
                assert_eq!(active.get() + slots.0.borrow().len(), permits);
                active.set(active.get() - 1);
            }),
            ..Default::default()
        };
        let result = run_process_pool(&[0, 1, 2, 3], &opts, |_, slot| {
            assert!(slot.is_some());
            active.set(active.get() + 1);
            peak.set(peak.get().max(active.get()));
            start_group(&cmd)
        });
        assert_eq!(peak.get(), width.max(1).min(permits));
        assert_eq!(result.units.len(), 4);
        assert_eq!(active.get(), 0);
        assert_eq!(slots.0.borrow().len(), permits);
    }
}

#[test]
fn deadline_and_pre_cancel_cover_the_slot_wait() {
    let slots = Slots(RefCell::default());
    for cancelled in [false, true] {
        let result = run_process_pool(
            &[0],
            &ProcessPoolOptions {
                slots: Some(&slots),
                cancel: Some(&AtomicBool::new(cancelled)),
                timeout_ms: Some(20),
                cleanup: Some(&|_| panic!("not started")),
                ..Default::default()
            },
            |_, _| panic!("no permits"),
        );
        assert_eq!(result.expired, !cancelled);
        assert_eq!(result.cancelled, cancelled);
        assert!(result.units.is_empty());
    }
}

#[test]
fn spawn_error_still_cleans_up_and_should_continue_stops_dispatch() {
    let dir = tempdir().unwrap();
    let mut cmd = shell(dir.path(), "");
    cmd.command = "absent".into();
    let cleaned = Cell::new(false);
    let report = run_process_pool(
        &[1, 2],
        &ProcessPoolOptions {
            concurrency: Some(1),
            should_continue: Some(&|| !cleaned.get()),
            cleanup: Some(&|_| assert!(!cleaned.replace(true))),
            ..Default::default()
        },
        |_, _| start_group(&cmd),
    );
    assert_eq!(report.units.len(), 1);
    assert!(report.units[0].exit.error.is_some());
    assert!(cleaned.get());
    assert!(!report.expired && !report.cancelled);
}

#[test]
fn panic_in_start_or_ended_releases_after_cleanup() {
    for fail_start in [true, false] {
        let dir = tempdir().unwrap();
        let slots = Slots(RefCell::new(vec![7]));
        let cleaned = Cell::new(false);
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_process_pool(
                &[0],
                &ProcessPoolOptions {
                    slots: Some(&slots),
                    ended: Some(&|_, _, _| panic!("ended")),
                    cleanup: Some(&|_| {
                        assert!(slots.0.borrow().is_empty());
                        cleaned.set(true);
                    }),
                    ..Default::default()
                },
                |_, _| {
                    assert!(!fail_start, "start");
                    start_group(&shell(dir.path(), "exit 0"))
                },
            )
        }));
        assert!(panic.is_err());
        assert!(cleaned.get());
        assert_eq!(*slots.0.borrow(), [7]);
    }
}

#[test]
fn a_completed_group_is_not_signalled_when_the_queue_is_cancelled() {
    let dir = tempdir().unwrap();
    let cancel = AtomicBool::new(false);
    let before = Cell::new(0);
    let result = run_process_pool(
        &[0, 1],
        &ProcessPoolOptions {
            cancel: Some(&cancel),
            before_signal: Some(&|_| before.set(before.get() + 1)),
            ..Default::default()
        },
        |_, _| {
            let mut group = start_group(&shell(dir.path(), "exit 0"));
            super::group::wait_for(|| group.try_wait().is_some());
            cancel.store(true, Ordering::Release);
            group
        },
    );
    assert!(result.cancelled);
    assert_eq!(result.units.len(), 1);
    assert!(!result.units[0].signalled);
    assert_eq!(before.get(), 0);
}
