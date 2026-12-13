//! For a dedicated Antigravity pre-tool process only. Neither filesystem work
//! nor a synchronous injected provider is interruptible by a socket deadline.
use std::{
    io,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread::{self, JoinHandle},
    time::Instant,
};

pub(super) struct Watchdog(Option<Sender<()>>, Option<JoinHandle<()>>);
impl Watchdog {
    pub(super) fn arm(by: Instant) -> io::Result<Self> {
        let (stop, rx) = mpsc::channel();
        let thread = thread::Builder::new().spawn(move || {
            if rx.recv_timeout(by.saturating_duration_since(Instant::now()))
                == Err(RecvTimeoutError::Timeout)
            {
                fail_open();
            }
        })?;
        Ok(Self(Some(stop), Some(thread)))
    }
}
impl Drop for Watchdog {
    fn drop(&mut self) {
        self.0.take();
        self.1.take().unwrap().join().expect("hook timer");
    }
}

#[allow(unsafe_code)]
fn fail_open() -> ! {
    // SAFETY: _exit takes no pointers. Do not flush buffers, wait on locks
    // or run destructors of a stalled hook. No output has been attempted.
    unsafe { libc::_exit(0) }
}
