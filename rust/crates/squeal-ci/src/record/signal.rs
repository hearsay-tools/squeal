//! POSIX forwarding for `ci record` (018 D8). A process has one set of
//! dispositions even when several threads are recording at the same time.
#![allow(unsafe_code)]

use std::{
    io,
    process::{Command, ExitStatus},
    sync::{
        Condvar, Mutex,
        atomic::{AtomicI32, Ordering},
    },
};

static CHILDREN: [AtomicI32; 16] = [const { AtomicI32::new(0) }; 16];
static HANDLERS: Mutex<Handlers> = Mutex::new(Handlers {
    users: 0,
    saved: Vec::new(),
});
static AVAILABLE: Condvar = Condvar::new();

extern "C" fn forward(signal: libc::c_int) {
    // No locks, allocations or Rust I/O in a signal handler. kill is
    // async-signal-safe. An exited child needs no retry or error reporting.
    for child in &CHILDREN {
        let pid = child.load(Ordering::SeqCst);
        if pid > 0 {
            // SAFETY: a positive PID targets one process, never a group.
            unsafe {
                libc::kill(pid, signal);
            }
        }
    }
}

struct Handlers {
    users: usize,
    saved: Vec<(libc::c_int, libc::sigaction)>,
}

impl Handlers {
    fn install(&mut self) -> io::Result<()> {
        // SAFETY: both structs are plain C records. The mask is initialized
        // by sigemptyset and the handler has the one-argument C ABI (no
        // SA_SIGINFO). sigaction copies the records; no pointer escapes.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = forward as *const () as libc::sighandler_t;
            action.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut action.sa_mask);
            for sig in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
                let mut old = std::mem::zeroed();
                if libc::sigaction(sig, &action, &mut old) != 0 {
                    let error = io::Error::last_os_error();
                    self.restore();
                    return Err(error);
                }
                self.saved.push((sig, old));
            }
        }
        Ok(())
    }

    fn restore(&mut self) {
        for (sig, old) in self.saved.drain(..) {
            // SAFETY: old is the disposition sigaction returned for this signal.
            if unsafe { libc::sigaction(sig, &old, std::ptr::null_mut()) } != 0 {
                eprintln!(
                    "squeal ci record: restoring signal {sig}: {}",
                    io::Error::last_os_error()
                );
            }
        }
    }
}

struct Slot(&'static AtomicI32);
impl Slot {
    // Reserve before spawn: an installation error or a full table must not
    // leave an unregistered child running. Negative slots are not targets.
    fn reserve() -> io::Result<Self> {
        let mut handlers = HANDLERS.lock().unwrap();
        loop {
            if let Some(slot) = CHILDREN.iter().find(|s| s.load(Ordering::SeqCst) == 0) {
                if handlers.users == 0 {
                    handlers.install()?;
                }
                handlers.users += 1;
                slot.store(-1, Ordering::SeqCst);
                return Ok(Self(slot));
            }
            handlers = AVAILABLE.wait(handlers).unwrap();
        }
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        self.0.store(0, Ordering::SeqCst);
        let mut handlers = HANDLERS.lock().unwrap();
        handlers.users -= 1;
        if handlers.users == 0 {
            handlers.restore();
        }
        AVAILABLE.notify_one();
    }
}

pub(super) fn run(command: &mut Command) -> io::Result<ExitStatus> {
    let slot = Slot::reserve()?;
    let mut child = command.spawn()?;
    slot.0.store(child.id() as i32, Ordering::SeqCst);
    child.wait()
}
