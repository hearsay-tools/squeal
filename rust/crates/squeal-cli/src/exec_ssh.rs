//! Remote half of `exec` (030 D3.4). The hold owner supplies the SSH target and token.
#[cfg(test)]
#[path = "../tests/remote/exec_ssh.rs"]
mod tests;

use sha2::{Digest, Sha256};
use squeal_remote::{exec_host::ExecSshTarget, ssh::shell_quote};
use std::{
    io::{self, IsTerminal},
    os::unix::process::ExitStatusExt,
    process::{Child, Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

pub struct RemoteCommand<'a> {
    pub ssh: &'a ExecSshTarget,
    pub tree_root: &'a str,
    pub env_path: &'a str,
    pub token: &'a str,
    pub command: &'a [String],
    pub tty: Option<bool>,
}

pub fn pid_file(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    format!(
        "../tmp/squeal-exec-{:016x}.pid",
        u64::from_be_bytes(digest[..8].try_into().unwrap())
    )
}

pub fn remote_script(c: &RemoteCommand<'_>) -> String {
    let root = shell_quote(c.tree_root);
    let path = shell_quote(c.env_path);
    let pid = pid_file(c.token);
    let command = c
        .command
        .iter()
        .map(|word| shell_quote(word))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "cd {root} || exit 126\nmkdir -p ../tmp && echo $$ > {pid}\nPATH={path}:\"$PATH\"; export PATH\ntrap : INT TERM HUP\n{command}"
    )
}

fn args(ssh: &ExecSshTarget, tty: bool, script: String) -> Vec<String> {
    let mut args = vec![
        if tty { "-t" } else { "-T" }.into(),
        "-o".into(),
        "BatchMode=yes".into(),
    ];
    args.extend_from_slice(&ssh.args);
    args.extend([ssh.destination.clone(), script]);
    args
}

pub fn remote_args(c: &RemoteCommand<'_>) -> Vec<String> {
    let tty = c.tty.unwrap_or_else(|| io::stdin().is_terminal());
    args(
        c.ssh,
        tty,
        format!("exec sh -c {}", shell_quote(&remote_script(c))),
    )
}

fn kill_args(c: &RemoteCommand<'_>, signal: &str) -> Vec<String> {
    let name = signal.strip_prefix("SIG").unwrap_or(signal);
    let script = format!(
        "cd {} && kill -s {name} -- \"-$(cat {})\"",
        shell_quote(c.tree_root),
        pid_file(c.token)
    );
    args(c.ssh, false, script)
}

#[derive(Debug)]
pub struct NotRun {
    pub failed: String,
    pub code: u8,
}

const SIGNALS: [(i32, &str); 3] = [
    (libc::SIGINT, "INT"),
    (libc::SIGTERM, "TERM"),
    (libc::SIGHUP, "HUP"),
];
// One exec per CLI process. Handlers only set bits. The child owner spawns
// the second ssh and alone decides whether the first can still be signalled.
static OWNER: Mutex<()> = Mutex::new(());
pub(crate) static INTERRUPTED: AtomicBool = AtomicBool::new(false);
pub(crate) static FORCE: AtomicBool = AtomicBool::new(false);
static PENDING: AtomicU32 = AtomicU32::new(0);
extern "C" fn received(signal: i32) {
    if PENDING.fetch_or(1 << signal, Ordering::Relaxed) != 0 {
        FORCE.store(true, Ordering::Release);
    }
    INTERRUPTED.store(true, Ordering::Release);
}
struct Handlers(Vec<(i32, libc::sigaction)>);
impl Handlers {
    #[allow(unsafe_code)]
    fn install() -> io::Result<Self> {
        FORCE.store(false, Ordering::Relaxed);
        INTERRUPTED.store(false, Ordering::Relaxed);
        PENDING.store(0, Ordering::Relaxed);
        let mut saved = Self(vec![]);
        // SAFETY: zero initializes plain C records, sigemptyset initializes the
        // mask and the one-argument C handler matches SA_SIGINFO being clear.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = received as *const () as libc::sighandler_t;
            action.sa_flags = libc::SA_RESTART;
            libc::sigemptyset(&mut action.sa_mask);
            for (signal, _) in SIGNALS {
                let mut old = std::mem::zeroed();
                if libc::sigaction(signal, &action, &mut old) != 0 {
                    return Err(io::Error::last_os_error());
                }
                saved.0.push((signal, old));
            }
        }
        Ok(saved)
    }
}
impl Drop for Handlers {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        for (signal, old) in self.0.drain(..) {
            // SAFETY: old is the saved disposition for this exact signal.
            if unsafe { libc::sigaction(signal, &old, std::ptr::null_mut()) } != 0 {
                eprintln!(
                    "squeal exec: restoring signal {signal}: {}",
                    io::Error::last_os_error()
                );
            }
        }
    }
}

#[allow(unsafe_code)]
fn fallback(child: &Child, signal: i32) {
    // SAFETY: only the owner calls this, before reaping the child. Its PID
    // cannot have been reused. No pointer is passed to kill.
    if unsafe { libc::kill(child.id() as i32, signal) } != 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(libc::ESRCH) {
            eprintln!("squeal exec: forwarding signal {signal}: {error}");
        }
    }
}

// Do not let a second ssh to an unreachable control socket keep the
// command or its cleanup alive. A timed-out delivery is a failed one.
fn stop_helper(helper: &mut Child) {
    if let Err(e) = helper.kill().and_then(|_| helper.wait()) {
        eprintln!("squeal exec: stopping signal forwarder: {e}");
    }
}

fn forward(
    program: &str,
    c: &RemoteCommand<'_>,
    child: &Child,
    pending: &mut Vec<(i32, Child, Instant)>,
) {
    let bits = PENDING.swap(0, Ordering::Relaxed);
    for (sig, name) in SIGNALS {
        if bits & (1 << sig) == 0 {
            continue;
        }
        match Command::new(program)
            .args(kill_args(c, name))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(helper) => pending.push((sig, helper, Instant::now())),
            Err(_) => fallback(child, sig),
        }
    }
    pending.retain_mut(|(sig, helper, started)| match helper.try_wait() {
        Ok(None) if started.elapsed() < Duration::from_secs(2) => true,
        Ok(None) => {
            stop_helper(helper);
            fallback(child, *sig);
            false
        }
        Ok(Some(status)) if status.success() => false,
        _ => {
            fallback(child, *sig);
            false
        }
    });
}

// Node's spawn diagnostics name the errno, not the localized strerror.
fn spawn_failure(program: &str, e: io::Error) -> NotRun {
    let name = match e.raw_os_error() {
        Some(libc::ENOENT) => "ENOENT",
        Some(libc::EACCES) => "EACCES",
        Some(libc::ENOTDIR) => "ENOTDIR",
        Some(libc::E2BIG) => "E2BIG",
        Some(libc::ETXTBSY) => "ETXTBSY",
        Some(libc::ENOEXEC) => "ENOEXEC",
        Some(libc::EPERM) => "EPERM",
        Some(libc::ELOOP) => "ELOOP",
        Some(libc::ENAMETOOLONG) => "ENAMETOOLONG",
        _ => {
            return NotRun {
                code: 126,
                failed: format!("could not run {program}: {e}"),
            };
        }
    };
    NotRun {
        code: if name == "ENOENT" { 127 } else { 126 },
        failed: format!("could not run {program}: spawn {program} {name}"),
    }
}

/// Keep the same handlers from admission through cleanup. A signal received
/// between a grant and spawn must not be reset by installing new handlers.
pub(crate) struct Signals {
    _handlers: Handlers,
    _owner: std::sync::MutexGuard<'static, ()>,
}

impl Signals {
    pub(crate) fn install() -> io::Result<Self> {
        let owner = OWNER.lock().unwrap_or_else(|e| e.into_inner());
        Ok(Self {
            _owner: owner,
            _handlers: Handlers::install()?,
        })
    }

    pub(crate) fn pending(&self) -> Option<(u8, &'static str)> {
        Self::signal()
    }

    pub(crate) fn finish(self) -> Option<(u8, &'static str)> {
        drop(self._handlers);
        Self::signal()
    }

    fn signal() -> Option<(u8, &'static str)> {
        let bits = PENDING.load(Ordering::Relaxed);
        SIGNALS
            .into_iter()
            .find(|(sig, _)| bits & (1 << sig) != 0)
            .map(|(sig, name)| (128 + sig as u8, name))
    }

    pub(crate) fn run_local(
        &self,
        command: &[String],
        cwd: &std::path::Path,
        spawned: impl FnOnce(&Child),
        mut tick: impl FnMut(),
    ) -> Result<u8, NotRun> {
        let mut cmd = Command::new(&command[0]);
        cmd.args(&command[1..]).current_dir(cwd);
        run_child(&command[0], cmd, spawned, |child| {
            let bits = PENDING.swap(0, Ordering::Relaxed);
            for (sig, _) in SIGNALS {
                if bits & (1 << sig) != 0 {
                    fallback(child, sig);
                }
            }
            tick();
        })
    }

    pub(crate) fn run_remote(
        &self,
        c: &RemoteCommand<'_>,
        spawned: impl FnOnce(&Child),
    ) -> Result<u8, NotRun> {
        let program = c.ssh.ssh.as_deref().unwrap_or("ssh");
        let mut cmd = Command::new(program);
        cmd.args(remote_args(c));
        let mut pending = vec![];
        let result = run_child(program, cmd, spawned, |child| {
            forward(program, c, child, &mut pending)
        });
        for (_, mut helper, _) in pending {
            stop_helper(&mut helper);
        }
        result
    }
}

fn run_child(
    program: &str,
    mut cmd: Command,
    spawned: impl FnOnce(&Child),
    mut tick: impl FnMut(&Child),
) -> Result<u8, NotRun> {
    let mut child = cmd.spawn().map_err(|e| spawn_failure(program, e))?;
    spawned(&child);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return Ok(status
                    .code()
                    .unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
                    as u8);
            }
            Ok(None) => tick(&child),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => {
                return Err(NotRun {
                    code: 126,
                    failed: format!("could not wait for {program}: {e}"),
                });
            }
        }
        thread::sleep(Duration::from_millis(10));
    }
}

pub fn run_remote(c: &RemoteCommand<'_>, spawned: impl FnOnce(&Child)) -> Result<u8, NotRun> {
    Signals::install()
        .map_err(|e| NotRun {
            code: 126,
            failed: format!("could not install signal handlers: {e}"),
        })?
        .run_remote(c, spawned)
}
