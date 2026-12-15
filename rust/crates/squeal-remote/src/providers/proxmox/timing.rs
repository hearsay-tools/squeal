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

use super::{PROXMOX, ProxmoxApi, is_retryable_race};
use crate::providers::bootstrap::{BootstrapAborted, pause};
use std::io::Read;

pub(super) fn check(cancel: Option<&AtomicBool>) -> MachineResult<()> {
    if stopped(cancel) {
        return Err(BootstrapAborted(PROXMOX.into()).into());
    }
    Ok(())
}

pub(super) fn random<const N: usize>() -> MachineResult<[u8; N]> {
    let mut bytes = [0; N];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes)
}
pub(super) fn jitter((min, max): (u64, u64), cancel: Option<&AtomicBool>) -> MachineResult<()> {
    let range = max.saturating_sub(min).max(1);
    pause(min + u64::from_ne_bytes(random()?) % range, cancel)
}
impl ProxmoxApi {
    /// A config, resize or power write plus its optional asynchronous task.
    pub(super) fn retry_task(
        &self,
        node: &str,
        attempts: u32,
        cancel: Option<&AtomicBool>,
        mut write: impl FnMut() -> MachineResult<Option<String>>,
    ) -> MachineResult<()> {
        let mut attempt = 1;
        loop {
            check(cancel)?;
            let result = write().and_then(|task| match task {
                Some(id) => self.wait_task(node, &id, cancel),
                None => Ok(()),
            });
            match result {
                Err(e)
                    if attempt < attempts && !stopped(cancel) && is_retryable_race(e.as_ref()) =>
                {
                    jitter(self.timing.retry_jitter_ms, cancel)?
                }
                other => return other,
            }
            attempt += 1;
        }
    }
}
