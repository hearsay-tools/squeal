//! The detached daemon and, on SIGKILL, its runner hosts become our children.
//! No process-group signals, no PID taken on trust from a file or from stats.
use rustix::{
    io::Errno,
    process::{
        Pid, PidfdFlags, Signal, WaitOptions, WaitStatus, child_subreaper, pidfd_open,
        pidfd_send_signal, set_child_subreaper, wait, waitpid,
    },
};
use squeal_daemon::{launch::ServerGuard, registration::cleanup_abandoned, scratch::Scratch};
use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

pub fn pid(value: &squeal_json::Value) -> Pid {
    let raw = i32::try_from(value.as_i64().unwrap()).unwrap();
    assert!(raw > 1);
    Pid::from_raw(raw).unwrap()
}

pub fn process(pid: Pid) -> PathBuf {
    PathBuf::from(format!("/proc/{}", pid.as_raw_nonzero()))
}

pub fn host(pid: Pid, parent: Pid, node: &Path) {
    assert_eq!(fs::read_link(process(pid).join("exe")).unwrap(), node);
    let status = fs::read_to_string(process(pid).join("status")).unwrap();
    let expected = format!("PPid:\t{}", parent.as_raw_nonzero());
    assert!(status.lines().any(|line| line == expected));
}

fn kill_child(pid: Pid) -> rustix::io::Result<()> {
    let fd = pidfd_open(pid, PidfdFlags::empty())?;
    if waitpid(Some(pid), WaitOptions::NOHANG)?.is_none() {
        pidfd_send_signal(&fd, Signal::KILL)?;
    }
    Ok(())
}

pub fn reap(pid: Pid) -> WaitStatus {
    let end = Instant::now() + Duration::from_secs(8);
    loop {
        if let Some((_, status)) = waitpid(Some(pid), WaitOptions::NOHANG).unwrap() {
            return status;
        }
        assert!(Instant::now() < end, "child {pid:?} still running");
        thread::sleep(Duration::from_millis(10));
    }
}

pub fn crash(daemon: Pid, busy: Pid) {
    kill_child(daemon).unwrap();
    assert_eq!(reap(daemon).terminating_signal(), Some(libc::SIGKILL));
    // The test never kills this host. EOF must end it before its test's gate timeout.
    let exit = reap(busy);
    assert!(exit.exited() || exit.signaled());
    no_children();
}

pub fn no_children() {
    assert!(drained(false), "orphaned descendants still running");
}

fn drained(cleanup: bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        match wait(WaitOptions::NOHANG) {
            Err(Errno::CHILD) => return true,
            Ok(Some(_)) | Err(Errno::INTR) => continue,
            Err(_) => return false,
            Ok(None) => (),
        }
        if cleanup && let Ok(tasks) = fs::read_dir("/proc/self/task") {
            for task in tasks.flatten() {
                if let Ok(list) = fs::read_to_string(task.path().join("children")) {
                    for raw in list.split_whitespace() {
                        if let Ok(n) = raw.parse()
                            && n > 1
                            && let Some(pid) = Pid::from_raw(n)
                        {
                            let _ = kill_child(pid);
                        }
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

pub struct Family<'a> {
    scratch: &'a Scratch,
    fixture: tempfile::TempDir,
    prior: Option<Pid>,
    pub owners: PathBuf,
}
impl<'a> Family<'a> {
    pub fn new(scratch: &'a Scratch, fixture: tempfile::TempDir) -> Self {
        let socket = scratch.socket().unwrap();
        let owners = socket.with_file_name(format!("owners-{}", scratch.clone_id()));
        assert!(!socket.try_exists().unwrap() && !owners.try_exists().unwrap());
        let prior = child_subreaper().unwrap();
        set_child_subreaper(Some(Pid::INIT)).unwrap();
        Self {
            scratch,
            owners,
            fixture,
            prior,
        }
    }
}
impl Drop for Family<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.cleanup();
        }
        let _ = set_child_subreaper(self.prior);
    }
}

impl Family<'_> {
    fn cleanup(&mut self) {
        if drained(true)
            && let Ok(_lock) = ServerGuard::acquire(self.scratch)
            && let Ok(socket) = self.scratch.socket()
        {
            // Both names were absent before the first ensure, are clone-specific
            // and are inside the private development directory, not the live one.
            if socket.exists() {
                let _ = fs::remove_file(socket);
            }
            if let Ok(entries) = fs::read_dir(&self.owners) {
                for entry in entries.take(32).flatten() {
                    let _ = cleanup_abandoned(&self.owners, &entry.file_name());
                }
                let _ = fs::remove_dir(&self.owners);
            }
        } else {
            // Never remove a clone while a surviving writer might still use it.
            self.fixture.disable_cleanup(true);
            eprintln!(
                "could not prove retirement; retained {:?}",
                self.fixture.path()
            );
        }
    }
}
