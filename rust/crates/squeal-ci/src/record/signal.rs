//! POSIX forwarding for `ci record` (018 D8). A process has one set of
//! dispositions even when several threads are recording at the same time.
#![allow(unsafe_code)]

mod pipe;
#[cfg(test)]
mod tests;

use std::{
    collections::BTreeMap,
    io,
    process::{Child, ExitStatus},
    sync::Mutex,
};

const SIGNALS: [i32; 3] = [libc::SIGTERM, libc::SIGINT, libc::SIGHUP];
static STATE: Mutex<ForwardState> = Mutex::new(ForwardState::new());

enum Slot {
    Pending(Vec<i32>),
    Running(libc::pid_t),
}

impl Slot {
    fn forward(&mut self, signal: i32) {
        match self {
            Self::Pending(queue) => queue.push(signal),
            Self::Running(pid) => {
                // SAFETY: the PID is a spawned child. Its owner must remove
                // this slot under the same mutex before reaping the child.
                if unsafe { libc::kill(*pid, signal) } != 0 {
                    let err = io::Error::last_os_error();
                    if err.raw_os_error() != Some(libc::ESRCH) {
                        eprintln!("squeal ci record: forwarding signal {signal} to {pid}: {err}");
                    }
                }
            }
        }
    }
}

struct ForwardState {
    slots: BTreeMap<u64, Slot>,
    reserved: u64,
    seen: u64,
    saved: Vec<(i32, libc::sigaction)>,
}

impl ForwardState {
    const fn new() -> Self {
        Self {
            slots: BTreeMap::new(),
            reserved: 0,
            seen: 0,
            saved: Vec::new(),
        }
    }

    // Each reservation writes one zero into the same FIFO as the handler.
    // Even bytes already read by the pump but waiting on our mutex cannot
    // reach a newer reservation. Older overlapping records still get them.
    fn receive(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            match byte {
                pipe::RESERVE => self.seen += 1,
                pipe::WAKE => (),
                signal => {
                    for (_, slot) in self.slots.range_mut(..=self.seen) {
                        slot.forward(i32::from(signal));
                    }
                }
            }
        }
        self.flush_overflow();
    }

    fn flush_overflow(&mut self) {
        let pending = pipe::take_overflow();
        for signal in SIGNALS {
            if pending & (1 << signal) != 0 {
                for slot in self.slots.values_mut() {
                    slot.forward(signal);
                }
            }
        }
    }

    fn install(&mut self) -> io::Result<()> {
        // SAFETY: both structs are plain C records. The mask is initialized
        // by sigemptyset and the handler has the one-argument C ABI (no
        // SA_SIGINFO). sigaction copies the records; no pointer escapes.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = pipe::forward as *const () as libc::sighandler_t;
            action.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut action.sa_mask);
            for sig in SIGNALS {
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

pub(super) struct ForwardGuard(u64);

impl ForwardGuard {
    pub(super) fn reserve() -> io::Result<Self> {
        let mut state = STATE.lock().unwrap();
        pipe::reserve()?;
        state.reserved += 1;
        // Coalesced signals predate the new slot. Never carry them over
        // from an earlier failed spawn, even if the pump has not run yet.
        state.flush_overflow();
        if state.slots.is_empty() {
            state.install()?;
        }
        let id = state.reserved;
        state.slots.insert(id, Slot::Pending(Vec::new()));
        Ok(Self(id))
    }

    pub(super) fn publish(&self, pid: u32) {
        let mut state = STATE.lock().unwrap();
        let slot = state.slots.get_mut(&self.0).unwrap();
        let Slot::Pending(queue) = slot else {
            unreachable!()
        };
        let mut child = Slot::Running(pid as libc::pid_t);
        for signal in queue.drain(..) {
            child.forward(signal);
        }
        *slot = child;
    }

    pub(super) fn wait(self, child: &mut Child) -> io::Result<ExitStatus> {
        // Wait without holding the forwarding mutex, leaving the PID pinned
        // until every in-flight send completes and the slot is gone.
        let mut info = std::mem::MaybeUninit::<libc::siginfo_t>::uninit();
        loop {
            // SAFETY: waitid writes a siginfo_t; we need only the return code.
            let rc = unsafe {
                libc::waitid(
                    libc::P_PID,
                    child.id() as libc::id_t,
                    info.as_mut_ptr(),
                    libc::WEXITED | libc::WNOWAIT,
                )
            };
            if rc == 0 {
                break;
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
        drop(self);
        child.wait()
    }
}

impl Drop for ForwardGuard {
    fn drop(&mut self) {
        let mut state = STATE.lock().unwrap();
        state.slots.remove(&self.0);
        if state.slots.is_empty() {
            state.restore();
        }
    }
}
