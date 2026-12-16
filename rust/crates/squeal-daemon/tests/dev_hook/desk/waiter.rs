//! Registration grace is not launch grace. After a real offline Open the
//! very next lookup can see either a busy launch or a Ready desk (032-260).
use super::*;

#[track_caller]
fn waiter_barrier(done: impl FnMut() -> bool) {
    crate::poll::until(Instant::now() + Duration::from_secs(3), 5, done);
}

// Own the direct, unreaped child throughout. Never leave a stopped waiter
// behind on a failing assertion, or wait out its hour-long idle budget.
pub(super) struct Waiter(Option<Child>);

impl Drop for Waiter {
    fn drop(&mut self) {
        if let Some(child) = self.0.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Waiter {
    #[allow(unsafe_code)]
    fn signal(&self, signal: libc::c_int) {
        let pid = self.0.as_ref().unwrap().id().try_into().unwrap();
        // SAFETY: this is our direct child. No other thread can reap it,
        // and we only send signals before collecting its exit status.
        assert_eq!(unsafe { libc::kill(pid, signal) }, 0);
    }

    #[allow(unsafe_code)]
    fn stopped(&self) -> bool {
        let pid = self.0.as_ref().unwrap().id();
        // SAFETY: waitid has a writable siginfo_t, initially all zeroes
        // for the no-event case. WSTOPPED alone cannot reap an exit.
        let mut info = unsafe { std::mem::zeroed::<libc::siginfo_t>() };
        let flags = libc::WSTOPPED | libc::WNOHANG;
        assert_eq!(
            unsafe { libc::waitid(libc::P_PID, pid, &mut info, flags) },
            0
        );
        info.si_code == libc::CLD_STOPPED
    }

    // SIGSTOP can freeze a grace poll inside WAL recovery. A simultaneous
    // debt read can then exhaust SQLite's protocol retries. Stop between
    // snapshots, before either the debt read or Open, never retry either.
    fn park(&self, _fixture: &Fixture) {
        let by = Instant::now() + Duration::from_secs(3);
        crate::poll::until(by, 5, || {
            self.signal(libc::SIGSTOP);
            crate::poll::until(by, 5, || self.stopped());
            #[cfg(target_os = "linux")]
            {
                let pid = self.0.as_ref().unwrap().id();
                let main = _fixture.scratch.database(StoreKind::Main).unwrap();
                for fd in fs::read_dir(format!("/proc/{pid}/fd")).unwrap() {
                    if fs::read_link(fd.unwrap().path()).unwrap() == main {
                        self.signal(libc::SIGCONT);
                        return false;
                    }
                }
            }
            true
        });
    }

    pub(super) fn resume(mut self) -> Output {
        self.signal(libc::SIGCONT);
        waiter_barrier(|| self.0.as_mut().unwrap().try_wait().unwrap().is_some());
        self.0.take().unwrap().wait_with_output().unwrap()
    }
}

pub(super) fn park_in_grace(f: &Fixture) -> Waiter {
    let first = Waiter(Some(f.spawn("claude-code", "waiter", event(&f.root, ""))));
    let key = f.key("main");
    let held = || waiter_lock::state(&f.scratch, &key).unwrap() == waiter_lock::State::Held;
    waiter_barrier(held);
    silent(f.run("claude-code", "waiter", event(&f.root, "")));

    // Sending STOP is not a barrier. Observe the stopped child before Open
    // publishes the generation. The original grace clock keeps running.
    first.park(f);
    assert!(held());
    assert!(!f.marker("launched") && f.debt("main").is_none());
    first
}

pub(super) fn cleanup(f: &Fixture) {
    let key = f.key("main");
    let state = || waiter_lock::state(&f.scratch, &key).unwrap();
    assert_eq!(state(), waiter_lock::State::Free);
    silent(f.run("claude-code", "session-end", event(&f.root, "")));
    assert_eq!(state(), waiter_lock::State::Absent);
}

#[test]
fn registered_waiter_refuses_a_launch_without_a_socket() {
    let f = Fixture::new();
    f.schema();
    pair::dev(
        &f.file.with_file_name("squeal-dev"),
        r#"
i=0
while [ ! -e "${0%/*}/done" ] && [ "$i" -lt 100 ]; do /bin/sleep 0.02; i=$((i+1)); done
"#,
    );
    let first = park_in_grace(&f);
    let mut opening = f.spawn("claude-code", "session-start", event(&f.root, "startup"));
    waiter_barrier(|| {
        assert!(opening.try_wait().unwrap().is_none());
        f.marker("launched")
    });
    let debt = f.debt("main").unwrap();
    assert!(debt.1);
    let busy = || {
        let lock = fs::File::open(f.scratch.launch_lock().unwrap()).unwrap();
        assert!(matches!(
            lock.try_lock_shared(),
            Err(fs::TryLockError::WouldBlock)
        ));
        assert!(!f.scratch.socket().unwrap().try_exists().unwrap());
    };
    busy();
    silent(first.resume());
    busy();
    fs::write(f.file.with_file_name("done"), []).unwrap();
    silent(opening.wait_with_output().unwrap());
    assert!(!f.marker("admitted") && !f.marker("voted") && !f.marker("probed"));
    assert_eq!(f.debt("main"), Some(debt));
    cleanup(&f);
}
