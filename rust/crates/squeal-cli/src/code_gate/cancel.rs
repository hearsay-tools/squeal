//! Catch signals until every owned process group is down. Only a JSON gate
//! translates an intercepted INT or TERM to a missing-report exit (020 D14.4).
use crate::exec_ssh::{INTERRUPTED, Signals};
use rustix::process::{Signal, getpid, kill_process};
use squeal_wire::{
    ClientError,
    runner::{CancelCause, Pending, Session},
};
use std::{
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
};

pub(crate) fn guard<T>(json_gate: bool, action: impl FnOnce() -> T) -> Result<T, u8> {
    let signals = Signals::install().map_err(|e| {
        eprintln!("squeal: installing signal handlers: {e}");
        2u8
    })?;
    let result = action();
    let Some((code, name)) = signals.finish() else {
        return Ok(result);
    };
    if json_gate && name != "HUP" {
        eprintln!(
            "squeal code: the gate's process ended on SIG{name} without a whole report, so stdout stays empty"
        );
        return Err(3);
    }
    let signal = Signal::from_named_raw(i32::from(code - 128)).unwrap();
    if let Err(e) = kill_process(getpid(), signal) {
        eprintln!("squeal: restoring SIG{name}: {e}");
    }
    Err(code)
}

pub(super) fn forced() -> bool {
    crate::exec_ssh::FORCE.load(Ordering::Acquire)
}

pub(super) fn interrupted() -> bool {
    INTERRUPTED.load(Ordering::Acquire)
}

// Give a runner time to stop a nested process group before losing the host.
pub(super) const FAST: Duration = Duration::from_millis(100);
pub(super) const GRACE: Duration = Duration::from_secs(3);
pub(super) fn wait<T>(
    mut p: Pending<T>,
    mut running: Option<&mut Session>,
) -> Result<T, ClientError> {
    let mut stop = None;
    loop {
        if let Some(reply) = p.try_take() {
            return reply;
        }
        if interrupted() {
            if let Some(host) = running.take() {
                let _delivery = host.cancel_with(p.id(), CancelCause::Stop, GRACE)?;
                stop = Some(Instant::now());
            }
            // Even a second interrupt must let the host receive the stop.
            let grace = if forced() { FAST } else { GRACE };
            if stop.is_none_or(|start| start.elapsed() >= grace) {
                return Err(ClientError::Closed);
            }
        }
        thread::park_timeout(Duration::from_millis(10));
    }
}
