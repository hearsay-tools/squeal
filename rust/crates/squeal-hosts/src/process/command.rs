//! Configured and manual commands share one argv-based execution path. The
//! caller owns consent and the log directory. This host writes no result store.
use super::group::{GroupProcessOptions, ProcessExit, start_with_logs};
use super::pool::{ProcessPoolOptions, run_process_pool};
use crate::identity::NativeIdentity;
use rustix::fs::{Mode, OFlags, open};
use squeal_json::{Value, object};
use squeal_keys::failure::{Described, describe_runner_failure};
use squeal_keys::volatile::TempRoots;
use squeal_worktree::WorktreeEnv;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub struct ProcessCommand {
    pub command: PathBuf,
    pub args: Vec<OsString>,
    pub stdout: PathBuf,
    pub stderr: PathBuf,
}

impl ProcessCommand {
    /// Absolute, run-specific log paths. They may already contain older runs.
    pub fn new(
        command: impl Into<PathBuf>,
        args: impl IntoIterator<Item = impl Into<OsString>>,
        stdout: impl Into<PathBuf>,
        stderr: impl Into<PathBuf>,
    ) -> Self {
        Self {
            command: command.into(),
            args: args.into_iter().map(Into::into).collect(),
            stdout: stdout.into(),
            stderr: stderr.into(),
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct CommandFailure {
    pub errors: Vec<Value>,
    pub described: Described,
}

#[derive(Debug, PartialEq)]
pub enum HostOutcome {
    Pass,
    /// The command ran and returned a nonzero exit code.
    Fail(CommandFailure),
    /// Execution failed, was interrupted or never started.
    Error(CommandFailure),
}

#[derive(Debug)]
pub struct CommandReport {
    pub identity: NativeIdentity,
    pub outcome: HostOutcome,
    pub exit: Option<ProcessExit>,
    pub expired: bool,
    pub cancelled: bool,
    pub stdout: PathBuf,
    pub stderr: PathBuf,
}

pub struct GenericProcessHost<'a> {
    worktree: &'a WorktreeEnv,
    roots: TempRoots,
    /// Instead of the worktree.
    pub cwd: Option<&'a Path>,
    pub nice: u8,
    pub idle_io: bool,
}

impl<'a> GenericProcessHost<'a> {
    pub fn new(worktree: &'a WorktreeEnv) -> Self {
        let temp = worktree.temp();
        let real = temp.canonicalize().unwrap_or_else(|_| temp.to_owned());
        let roots = TempRoots::new(&[
            temp.to_string_lossy(),
            real.to_string_lossy(),
            "/tmp".into(),
        ]);
        Self {
            worktree,
            roots,
            cwd: None,
            nice: super::DEFAULT_NICE,
            idle_io: false,
        }
    }

    pub fn run(
        &self,
        command: &ProcessCommand,
        options: &ProcessPoolOptions<'_, ProcessCommand>,
    ) -> CommandReport {
        let mut logs = Vec::new();
        let mut pool = run_process_pool(std::slice::from_ref(command), options, |cmd, _| {
            let mut group =
                GroupProcessOptions::new(self.worktree, &cmd.command, &cmd.stdout, &cmd.stderr);
            group.args.clone_from(&cmd.args);
            if let Some(cwd) = self.cwd {
                group.cwd = cwd.into();
            }
            group.nice = self.nice;
            group.idle_io = self.idle_io;
            start_with_logs(&group, |stdout, stderr| {
                logs.push((cmd.stderr.clone(), diagnostic_reader(&cmd.stderr, stderr)));
                logs.push((cmd.stdout.clone(), diagnostic_reader(&cmd.stdout, stdout)));
            })
        });
        let exit = pool.units.pop().map(|unit| unit.exit);
        self.report(command, exit, logs, (pool.cancelled, pool.expired))
    }

    /// Of a command that something else ran, which wrote only here.
    pub(crate) fn ended(
        &self,
        command: &ProcessCommand,
        exit: Option<ProcessExit>,
        cut: (bool, bool),
    ) -> CommandReport {
        let logs = [&command.stderr, &command.stdout].map(|p| (p.clone(), File::open(p)));
        self.report(command, exit, logs.into(), cut)
    }

    fn report(
        &self,
        command: &ProcessCommand,
        exit: Option<ProcessExit>,
        logs: Vec<(PathBuf, io::Result<File>)>,
        (cancelled, expired): (bool, bool),
    ) -> CommandReport {
        let outcome = if cancelled {
            self.error("command cancelled")
        } else if expired {
            self.error("command timed out")
        } else if let Some(exit) = &exit {
            self.outcome(exit, logs)
        } else {
            self.error("command not started")
        };
        CommandReport {
            identity: NativeIdentity::current(),
            outcome,
            exit,
            expired,
            cancelled,
            stdout: command.stdout.clone(),
            stderr: command.stderr.clone(),
        }
    }

    fn outcome(&self, exit: &ProcessExit, logs: Vec<(PathBuf, io::Result<File>)>) -> HostOutcome {
        if let Some(error) = &exit.error {
            return self.error(error);
        }
        if let Some(signal) = exit.signal {
            return self.error(&format!("command terminated by signal {signal}"));
        }
        let Some(code) = exit.code else {
            return self.error("missing process exit code");
        };
        if code == 0 {
            return HostOutcome::Pass;
        }
        let mut message = format!("command exited with code {code}");
        for (path, reader) in logs {
            match reader.and_then(diagnostic) {
                Ok(text) if text.trim().is_empty() => continue,
                Ok(text) => {
                    message = text;
                    break;
                }
                Err(error) => return self.error(&format!("read {}: {error}", path.display())),
            }
        }
        HostOutcome::Fail(self.failure("ProcessError", &message))
    }

    fn error(&self, message: &str) -> HostOutcome {
        HostOutcome::Error(self.failure("ExecutionError", message))
    }

    fn failure(&self, name: &str, message: &str) -> CommandFailure {
        let errors = vec![object! { "name" => name, "message" => message }];
        let described = describe_runner_failure(&self.roots, &errors, None);
        CommandFailure { errors, described }
    }
}

// Keep a reader independent of the child's write-only descriptor. A log
// rotated at cleanup must not contribute the next run's diagnostic.
fn diagnostic_reader(path: &Path, writer: &File) -> io::Result<File> {
    use std::os::unix::fs::MetadataExt;
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let mut reader = File::from(open(path, flags, Mode::empty())?);
    let before = writer.metadata()?;
    let opened = reader.metadata()?;
    if (opened.dev(), opened.ino()) != (before.dev(), before.ino()) {
        return Err(io::Error::other("log replaced before command start"));
    }
    reader.seek(SeekFrom::Start(before.len()))?;
    Ok(reader)
}

/// Only project a bounded prefix. Full output stays in the append-only logs.
fn diagnostic(reader: File) -> io::Result<String> {
    let mut bytes = vec![];
    reader.take(64 * 1024).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
