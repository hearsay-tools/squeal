use crate::provider::MachineResult;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub(super) fn stopped(signal: Option<&AtomicBool>) -> bool {
    signal.is_some_and(|s| s.load(Ordering::Acquire))
}

/// Aggregate a caller's cancellation and a wall-clock budget spanning
/// multiple calls (including CONNECT, TLS, pool fallback and pagination).
pub(super) fn bounded<T>(
    deadline: Instant,
    signal: Option<&AtomicBool>,
    run: impl FnOnce(&AtomicBool) -> MachineResult<T>,
) -> MachineResult<T> {
    let cut = AtomicBool::new(stopped(signal) || Instant::now() >= deadline);
    thread::scope(|scope| {
        let (done, rx) = mpsc::channel();
        let flag = &cut;
        let watch = thread::Builder::new().spawn_scoped(scope, move || {
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() || stopped(signal) {
                    flag.store(true, Ordering::Release);
                    break;
                }
                if !matches!(
                    rx.recv_timeout(left.min(Duration::from_millis(5))),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
            }
        })?;
        let result = run(&cut);
        let _ = done.send(());
        watch.join().expect("deadline watcher");
        result
    })
}
