//! One independently signalled process group, with append-only logs.
#[path = "pgrp.rs"]
mod pgrp;
use rustix::fs::{Access, access};
pub use rustix::process::Signal;
use rustix::process::{
    Pid, WaitIdOptions, getpriority_process, kill_process_group, setpriority_process,
};
use squeal_worktree::WorktreeEnv;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct GroupProcessOptions {
    pub command: PathBuf,
    pub args: Vec<OsString>,
    pub cwd: PathBuf,
    pub env: BTreeMap<OsString, OsString>,
    pub stdout: PathBuf,
    pub stderr: PathBuf,
    pub nice: u8,
    pub idle_io: bool,
}

/// A command of the worktree whose three pipes belong to the caller.
pub fn piped(tree: &WorktreeEnv, name: &str, args: Vec<String>) -> io::Result<Command> {
    let own = GroupProcessOptions::new(tree, name, "", "");
    let mut command = own.prepare(&own.resolve(Path::new(name))?);
    command
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    Ok(command)
}

impl GroupProcessOptions {
    pub fn new(
        worktree: &WorktreeEnv,
        command: impl Into<PathBuf>,
        stdout: impl Into<PathBuf>,
        stderr: impl Into<PathBuf>,
    ) -> Self {
        Self {
            command: command.into(),
            args: vec![],
            cwd: worktree.root().into(),
            env: worktree.vars().clone(),
            stdout: stdout.into(),
            stderr: stderr.into(),
            nice: super::DEFAULT_NICE,
            idle_io: false,
        }
    }

    // Resolve against the supplied cwd and PATH, never libc's default search path.
    fn resolve(&self, name: &Path) -> io::Result<PathBuf> {
        if name.parent().is_some_and(|p| !p.as_os_str().is_empty()) {
            return Ok(self.cwd.join(name));
        }
        self.env
            .get(OsStr::new("PATH"))
            .into_iter()
            .flat_map(std::env::split_paths)
            .map(|dir| self.cwd.join(dir).join(name))
            .find(|path| path.is_file() && access(path, Access::EXEC_OK).is_ok())
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "not executable on worktree PATH")
            })
    }

    fn prepare(&self, path: &Path) -> Command {
        let mut command = Command::new(path);
        command
            .current_dir(&self.cwd)
            .env_clear()
            .envs(&self.env)
            .stdin(Stdio::null())
            .process_group(0);
        command
    }

    fn idle_wrapper(&self) -> Option<Command> {
        if !cfg!(target_os = "linux") || !self.idle_io {
            return None;
        }
        let bin = self.resolve(Path::new("ionice")).ok()?;
        let wrapper = || {
            let mut cmd = self.prepare(&bin);
            cmd.args(["-c", "3", "--"]);
            cmd
        };
        // Availability includes permission. Keep the probe inside its own group
        // and bounded even if a worktree's ionice is a broken wrapper.
        let mut probe = wrapper();
        probe
            .arg("/usr/bin/true")
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let mut proc = GroupProcess::spawn(&mut probe, 0).ok()?;
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(250) {
            if let Some(exit) = proc.try_wait() {
                return (exit.code == Some(0) && exit.error.is_none()).then(wrapper);
            }
            thread::sleep(Duration::from_millis(2));
        }
        None
    }

    fn spawn(&self, logs: impl FnOnce(&File, &File)) -> io::Result<GroupProcess> {
        if !self.cwd.is_absolute() || !self.stdout.is_absolute() || !self.stderr.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected absolute cwd and log paths",
            ));
        }
        let stdout = append(&self.stdout)?;
        let stderr = append(&self.stderr)?;
        logs(&stdout, &stderr);
        let program = self.resolve(&self.command)?;
        let mut command = if let Some(mut wrapper) = self.idle_wrapper() {
            wrapper.arg(program);
            wrapper
        } else {
            let mut command = self.prepare(&program);
            command.arg0(&self.command);
            command
        };
        command.args(&self.args).stdout(stdout).stderr(stderr);
        GroupProcess::spawn(&mut command, self.nice)
    }
}

fn append(path: &Path) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags, open};
    let flags = OFlags::WRONLY
        | OFlags::CREATE
        | OFlags::APPEND
        | OFlags::CLOEXEC
        | OFlags::NOFOLLOW
        | OFlags::NONBLOCK;
    open(path, flags, Mode::RUSR | Mode::WUSR)
        .map(File::from)
        .map_err(|e| io::Error::other(format!("{}: {e}", path.display())))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProcessExit {
    pub code: Option<i32>,
    /// Unix signal number (not 128 + signal).
    pub signal: Option<i32>,
    pub error: Option<String>,
}

impl ProcessExit {
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            error: Some(message.into()),
            ..Self::default()
        }
    }
}

/// Start errors are exits too: the pool delivers them through the same cleanup path.
pub fn start_group(options: &GroupProcessOptions) -> GroupProcess {
    start_with_logs(options, |_, _| {})
}

/// Spawn a caller-configured command (such as piped stdio) in its own process group.
pub fn spawn_stdio(command: &mut Command) -> io::Result<GroupProcess> {
    GroupProcess::spawn(command.process_group(0), 0)
}

/// Pin diagnostic readers to the actual append handles before the child starts.
pub(super) fn start_with_logs(
    options: &GroupProcessOptions,
    logs: impl FnOnce(&File, &File),
) -> GroupProcess {
    options.spawn(logs).unwrap_or_else(|e| GroupProcess {
        child: Arc::default(),
        waiter: None,
        exit: Some(ProcessExit::error(format!(
            "spawn {} in {}: {e}",
            options.command.display(),
            options.cwd.display()
        ))),
    })
}

pub struct GroupProcess {
    child: Arc<Mutex<Option<Child>>>,
    waiter: Option<JoinHandle<ProcessExit>>,
    exit: Option<ProcessExit>,
}

impl GroupProcess {
    fn spawn(command: &mut Command, nice: u8) -> io::Result<Self> {
        let child = command.spawn()?;
        squeal_wire::memory::ends_before_us(child.id());
        let pid = Pid::from_child(&child);
        // Best effort, like lowerProcess. Never raise an inherited priority.
        let nice = i32::from(nice.min(19));
        if nice > 0 && getpriority_process(Some(pid)).is_ok_and(|current| current < nice) {
            let _ = setpriority_process(Some(pid), nice);
        }
        let mut group = Self {
            child: Arc::new(Mutex::new(Some(child))),
            waiter: None,
            exit: None,
        };
        let shared = group.child.clone();
        group.waiter = Some(thread::Builder::new().spawn(move || {
            // Keep the leader waitable until the last group signal. Its pid cannot
            // be recycled between observing exit and killing the survivors.
            let observed = pgrp::exited(pid, WaitIdOptions::empty());
            let mut child = shared.lock().unwrap().take().unwrap();
            let mut errors = Vec::new();
            pgrp::cleanup(
                pid,
                observed,
                kill_process_group(pid, Signal::KILL),
                pgrp::membership,
                &mut errors,
            );
            let mut exit = ProcessExit::default();
            match child.wait() {
                Ok(status) => {
                    exit.code = status.code();
                    exit.signal = status.signal();
                }
                Err(e) => errors.push(format!("wait {pid}: {e}")),
            }
            exit.error = (!errors.is_empty()).then(|| errors.join("; "));
            exit
        })?);
        Ok(group)
    }

    /// The pipes of a command that has them, once.
    pub(crate) fn pipes(&self) -> Option<(ChildStdin, ChildStdout)> {
        let mut child = self.child.lock().ok()?;
        let child = child.as_mut()?;
        Some((child.stdin.take()?, child.stdout.take()?))
    }

    /// Non-owning observation. The waiter removes the child before reaping it.
    pub fn live_pid(&self) -> impl Fn() -> Option<u32> + Send + Sync + use<> {
        let child = Arc::downgrade(&self.child);
        move || child.upgrade()?.lock().ok()?.as_ref().map(Child::id)
    }

    pub fn kill(&self, sig: Signal) -> io::Result<()> {
        if let Some(child) = self.child.lock().unwrap().as_ref() {
            let pid = Pid::from_child(child);
            pgrp::caller(pid, kill_process_group(pid, sig), pgrp::membership)?;
        }
        Ok(())
    }

    pub fn try_wait(&mut self) -> Option<ProcessExit> {
        if self.waiter.as_ref().is_some_and(JoinHandle::is_finished) {
            self.join();
        }
        self.exit.clone()
    }

    pub fn wait(mut self) -> ProcessExit {
        self.join();
        self.exit.take().unwrap()
    }

    fn join(&mut self) {
        if let Some(waiter) = self.waiter.take() {
            self.exit = Some(
                waiter
                    .join()
                    .unwrap_or_else(|_| ProcessExit::error("group waiter panicked")),
            );
        }
    }
}

impl Drop for GroupProcess {
    fn drop(&mut self) {
        let _ = self.kill(Signal::KILL);
        self.join();
        // Also reap if spawning the waiter itself failed.
        if let Some(mut child) = self.child.lock().unwrap().take() {
            let _ = child.wait();
        }
    }
}
