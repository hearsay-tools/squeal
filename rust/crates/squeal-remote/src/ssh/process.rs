use rustix::process::{Pid, Signal, kill_process};
use std::{
    io,
    os::unix::process::CommandExt,
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus},
    thread,
    time::{Duration, Instant},
};

pub(super) const TICK: Duration = Duration::from_millis(5);

/// Keep the leader a child we reap, but outside the daemon's process group.
/// Never signal its group: it may also contain a master serving other channels.
pub struct SshChild {
    child: Option<Child>,
    pub stdin: Option<ChildStdin>,
    pub stdout: Option<ChildStdout>,
    pub stderr: Option<ChildStderr>,
}

impl SshChild {
    pub(super) fn spawn(cmd: &mut Command) -> io::Result<Self> {
        let mut child = cmd.process_group(0).spawn()?;
        Ok(Self {
            stdin: child.stdin.take(),
            stdout: child.stdout.take(),
            stderr: child.stderr.take(),
            child: Some(child),
        })
    }

    pub fn id(&self) -> u32 {
        self.child.as_ref().unwrap().id()
    }
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.as_mut().unwrap().try_wait()
    }

    pub(super) fn wait_for(&mut self, timeout: Duration) -> bool {
        let start = Instant::now();
        loop {
            match self.try_wait() {
                Ok(Some(_)) => return true,
                Ok(None) if start.elapsed() < timeout => thread::sleep(TICK),
                _ => return false,
            }
        }
    }

    /// Close stdin and wait up to the caller's bound. Drop to terminate on timeout.
    pub fn wait_timeout(&mut self, timeout: Duration) -> io::Result<Option<ExitStatus>> {
        self.stdin.take();
        self.wait_for(timeout);
        self.try_wait()
    }
}

impl Drop for SshChild {
    fn drop(&mut self) {
        self.stdin.take();
        self.stdout.take();
        self.stderr.take();
        if !matches!(self.try_wait(), Ok(None)) {
            return;
        }
        let pid = Pid::from_raw(self.id() as i32).unwrap();
        let _ = kill_process(pid, Signal::TERM);
        if self.wait_for(Duration::from_millis(50)) {
            return;
        }
        let _ = self.child.as_mut().unwrap().kill();
        if !self.wait_for(Duration::from_millis(250)) {
            // A stuck kernel wait must not hold up the daemon's exit.
            let mut child = self.child.take().unwrap();
            thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}
