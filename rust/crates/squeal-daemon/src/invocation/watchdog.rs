//! Dedicated stdio process only. Filesystem work and an injected provider
//! cannot be interrupted by a socket deadline. The watchdog never runs them.
use std::{
    io,
    sync::mpsc::{self, RecvTimeoutError, SyncSender},
    thread::{self, JoinHandle},
    time::Instant,
};

pub(super) struct Watchdog {
    update: Option<SyncSender<(Instant, u8)>>,
    thread: Option<JoinHandle<()>>,
}

impl Watchdog {
    pub(super) fn arm(mut by: Instant) -> io::Result<Self> {
        let (update, rx) = mpsc::sync_channel(0);
        let thread = thread::Builder::new().spawn(move || {
            let mut exit = 0;
            loop {
                match rx.recv_timeout(by.saturating_duration_since(Instant::now())) {
                    Ok(next) => (by, exit) = next,
                    Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) => expire(exit),
                }
            }
        })?;
        Ok(Self {
            update: Some(update),
            thread: Some(thread),
        })
    }

    /// Rendezvous before writing. There can be no pending pre-tool interrupt
    /// once the receiver takes the new deadline.
    pub(super) fn set(&self, by: Instant, exit: u8) -> bool {
        self.update.as_ref().unwrap().send((by, exit)).is_ok()
    }
}
impl Drop for Watchdog {
    fn drop(&mut self) {
        self.update.take();
        self.thread.take().unwrap().join().expect("hook timer");
    }
}

#[allow(unsafe_code)]
fn expire(code: u8) -> ! {
    // SAFETY: _exit takes no pointers. No flush, lock or destructor of a
    // stalled hook. A wake keeps exit 2 even when its write didn't finish.
    unsafe { libc::_exit(code.into()) }
}
