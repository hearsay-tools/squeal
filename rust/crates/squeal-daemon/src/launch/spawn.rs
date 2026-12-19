use super::remaining;
use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// New session and transient Linux user scope.
    Scope,
    /// New session only. Does not leave the caller's cgroup.
    Setsid,
}

/// Absolute daemon executable and literal argv. No ambient worktree environment.
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub runtime_dir: Option<OsString>,
    pub bus_address: Option<OsString>,
}

impl Launch {
    pub fn new(program: &Path) -> Self {
        Self {
            program: program.into(),
            args: vec![],
            runtime_dir: None,
            bus_address: None,
        }
    }

    #[cfg(target_os = "linux")]
    fn scope(&self) -> Command {
        let mut cmd = Command::new("/usr/bin/systemd-run");
        cmd.env_clear()
            .args(["--user", "--scope", "--collect", "-q", "--"]);
        if let Some(dir) = &self.runtime_dir {
            cmd.env("XDG_RUNTIME_DIR", dir);
        }
        if let Some(bus) = &self.bus_address {
            cmd.env("DBUS_SESSION_BUS_ADDRESS", bus);
        }
        cmd
    }

    #[cfg(target_os = "linux")]
    fn mode(&self, deadline: Instant) -> io::Result<Mode> {
        // Exit 1 from a real scope is ambiguous: it might be the daemon's
        // own exit code. Only test availability with a harmless command.
        let mut check = self.scope();
        check.arg("/usr/bin/true").stdin(Stdio::null());
        let status = run(check, deadline, Mode::Scope)?
            .exit
            .recv_timeout(remaining(deadline)?)
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "daemon scope probe timed out"))?;
        match status {
            Ok(s) if s.success() => Ok(Mode::Scope),
            Ok(_) => Ok(Mode::Setsid),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied
                ) =>
            {
                Ok(Mode::Setsid)
            }
            Err(e) => Err(e),
        }
    }

    pub(super) fn start(&self, lifetime: File, deadline: Instant) -> io::Result<Started> {
        if !self.program.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "absolute daemon executable required",
            ));
        }
        #[cfg(target_os = "linux")]
        if self.mode(deadline)? == Mode::Scope {
            let mut cmd = self.scope();
            cmd.arg(&self.program).args(&self.args).stdin(lifetime);
            return run(cmd, deadline, Mode::Scope);
        }
        let mut cmd = Command::new(&self.program);
        cmd.env_clear().args(&self.args).stdin(lifetime);
        if let Some(dir) = &self.runtime_dir {
            cmd.env("XDG_RUNTIME_DIR", dir);
        }
        run(cmd, deadline, Mode::Setsid)
    }
}

pub(super) struct Started {
    pub mode: Mode,
    pub pid: Receiver<u32>,
    exit: Receiver<io::Result<ExitStatus>>,
}

impl Started {
    pub fn check(&self) -> io::Result<()> {
        match self.exit.try_recv() {
            Ok(Ok(status)) => Err(io::Error::other(format!(
                "daemon exited before ready: {status}"
            ))),
            Ok(Err(e)) => Err(e),
            Err(TryRecvError::Disconnected) => Err(io::Error::other("lost daemon reaper")),
            Err(TryRecvError::Empty) => Ok(()),
        }
    }
}

// The caller can be long-lived. Reap even after a successful or timed-out
// handshake. Establish the reaper before the fork so thread failure is safe.
#[allow(unsafe_code)]
fn run(mut cmd: Command, deadline: Instant, mode: Mode) -> io::Result<Started> {
    cmd.current_dir("/")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: the post-fork child only calls async-signal-safe setsid.
    unsafe {
        cmd.pre_exec(|| rustix::process::setsid().map(|_| ()).map_err(Into::into));
    }
    let (spawned, pid) = mpsc::sync_channel(1);
    let (tx, rx) = mpsc::sync_channel(1);
    thread::Builder::new()
        .name("daemon-reaper".into())
        .spawn(move || {
            let child = remaining(deadline).and_then(|_| cmd.spawn());
            drop(cmd); // Drop the parent's lifetime fd before waiting. Never unlock.
            let _ = tx.send(child.and_then(|mut c| {
                let _ = spawned.send(c.id());
                c.wait()
            }));
        })?;
    Ok(Started {
        mode,
        pid,
        exit: rx,
    })
}
