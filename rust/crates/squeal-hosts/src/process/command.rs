//! Configured and manual commands share one argv-based execution path. The
//! caller owns consent and the log directory. This host writes no result store.
use super::group::{GroupProcessOptions, ProcessExit, start_group};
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
            nice: super::DEFAULT_NICE,
            idle_io: false,
        }
    }

    pub fn run(
        &self,
        command: &ProcessCommand,
        options: &ProcessPoolOptions<'_, ProcessCommand>,
    ) -> CommandReport {
        let mut offsets = None;
        let mut pool = run_process_pool(std::slice::from_ref(command), options, |cmd, _| {
            let mut group =
                GroupProcessOptions::new(self.worktree, &cmd.command, &cmd.stdout, &cmd.stderr);
            group.args.clone_from(&cmd.args);
            group.nice = self.nice;
            group.idle_io = self.idle_io;
            if cmd.stderr.is_absolute() && cmd.stdout.is_absolute() {
                offsets = Some([Log::snapshot(&cmd.stderr), Log::snapshot(&cmd.stdout)]);
            }
            start_group(&group)
        });
        let exit = pool.units.pop().map(|unit| unit.exit);
        let outcome = if pool.cancelled {
            self.error("command cancelled")
        } else if pool.expired {
            self.error("command timed out")
        } else if let Some(exit) = &exit {
            self.outcome(exit, offsets)
        } else {
            self.error("command not started")
        };
        CommandReport {
            identity: NativeIdentity::current(),
            outcome,
            exit,
            expired: pool.expired,
            cancelled: pool.cancelled,
            stdout: command.stdout.clone(),
            stderr: command.stderr.clone(),
        }
    }

    fn outcome(&self, exit: &ProcessExit, logs: Option<[Log; 2]>) -> HostOutcome {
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
        for log in logs.into_iter().flatten() {
            match log.diagnostic() {
                Ok(text) if text.trim().is_empty() => continue,
                Ok(text) => {
                    message = text;
                    break;
                }
                Err(error) => return self.error(&format!("read {}: {error}", log.path.display())),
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

struct Log {
    path: PathBuf,
    offset: io::Result<u64>,
}

impl Log {
    fn snapshot(path: &Path) -> Self {
        let offset = match path.symlink_metadata() {
            Ok(metadata) => Ok(metadata.len()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(0),
            Err(e) => Err(e),
        };
        Self {
            path: path.into(),
            offset,
        }
    }

    /// Only project a bounded prefix. Full output stays in the append-only logs.
    fn diagnostic(&self) -> io::Result<String> {
        let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
        let mut file = File::from(open(&self.path, flags, Mode::empty())?);
        let offset = self
            .offset
            .as_ref()
            .map_err(|e| io::Error::other(e.to_string()))?;
        file.seek(SeekFrom::Start(*offset))?;
        let mut bytes = vec![];
        file.take(64 * 1024).read_to_end(&mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}
