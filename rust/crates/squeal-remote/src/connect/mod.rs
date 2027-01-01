//! Remote runner session (021 D9-D14, 026 D8-D16). The manual command
//! channel shares bundle and tree preparation but never starts an adapter.
mod adapter;
pub(crate) mod channel;
mod exit;
mod export;
pub(crate) use export::Export;
mod open;
pub use open::{OpenCalls, Step};
mod paths;
mod pump;
mod session;
use crate::{
    bundle::{Ensured, ensure_bundle, read_bundle},
    commands_there::{CommandError, CommandNeeds, CommandsThere, commands_there, ssh_look},
    provider::{RemotePlaces, SshTarget},
    settings::Coverage,
    ssh::{RunOptions, spawn_ssh, watched},
};
pub use adapter::*;
use channel::Channel;
pub use paths::*;
pub use session::*;
use squeal_json::{JsString, Value};
use squeal_keys::files::ObjectFormat;
use squeal_wire::{BUNDLE_VERSION, Event, HostRunner, WireError};
use squeal_worktree::WorktreeEnv;
use std::{
    fmt, io,
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
};

pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    RemoteRefusal(JsString),
    /// A negative reply that does not end the session.
    Rejected(JsString),
    Lost {
        reason: JsString,
        timed_out: bool,
    },
    Other(String),
}
impl Error {
    fn lost(reason: impl Into<JsString>) -> Self {
        Self::Lost {
            reason: reason.into(),
            timed_out: false,
        }
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RemoteRefusal(s) | Self::Rejected(s) | Self::Lost { reason: s, .. } => s.fmt(f),
            Self::Other(s) => s.fmt(f),
        }
    }
}
impl std::error::Error for Error {}
impl From<String> for Error {
    fn from(s: String) -> Self {
        Self::Other(s)
    }
}
impl From<&str> for Error {
    fn from(s: &str) -> Self {
        Self::Other(s.to_owned())
    }
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Other(e.to_string())
    }
}
impl From<WireError> for Error {
    fn from(e: WireError) -> Self {
        Self::Other(e.to_string())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Deadlines {
    pub ssh_ms: u64,
    pub install_ms: u64,
    pub setup_ms: u64,
    pub call_ms: u64,
    pub start_ms: u64,
    pub alive_ms: u64,
    pub run_margin_ms: u64,
    pub run_idle_ms: u64,
    pub cancel_ms: u64,
    pub close_ms: u64,
}
impl Default for Deadlines {
    fn default() -> Self {
        Self {
            ssh_ms: 120_000,
            install_ms: 1_800_000,
            setup_ms: crate::remote_setup::SETUP_MS + 60_000,
            call_ms: 120_000,
            start_ms: 300_000,
            alive_ms: 30_000,
            run_margin_ms: 300_000,
            run_idle_ms: 1_800_000,
            cancel_ms: 60_000,
            close_ms: 30_000,
        }
    }
}
/// Observes events on the I/O thread. For asynchronous beforeForce work,
/// use `Launch::before_force` instead of scheduling it from this observer.
pub type EventHook = Arc<dyn Fn(&Event) + Send + Sync>;
/// Enqueue the reading without blocking the I/O thread. Invoke `done` once
/// the reading finishes (even on failure). It acknowledges only this run.
pub type BeforeForceHook = Arc<dyn Fn(i64, &Value, Box<dyn FnOnce() + Send>) + Send + Sync>;
pub type Logger = Arc<dyn Fn(&JsString) + Send + Sync>;
#[derive(Clone)]
pub struct Launch {
    pub env: Arc<WorktreeEnv>,
    pub target: SshTarget,
    pub places: RemotePlaces,
    pub cli: PathBuf,
    pub runner: HostRunner,
    pub nice: u8,
    pub deadlines: Deadlines,
    pub setup: Option<String>,
    pub log: Logger,
    pub before_force: BeforeForceHook,
    /// Set once the daemon stops: no call outlives it by more than
    /// `STOP_GRACE` (`State::abandon`).
    pub exit: Arc<AtomicBool>,
    /// The owner may still be waiting for this host when its tree is read.
    pub(crate) export: Export,
    /// Set once ssh let a command in.
    pub let_in: Arc<AtomicBool>,
    /// What its channel waits for.
    pub open_calls: OpenCalls,
}
impl Launch {
    pub fn new(
        env: Arc<WorktreeEnv>,
        target: SshTarget,
        places: RemotePlaces,
        cli: PathBuf,
        runner: HostRunner,
    ) -> Self {
        Self {
            env,
            target,
            places,
            cli,
            runner,
            nice: 10,
            deadlines: Deadlines::default(),
            setup: None,
            log: Arc::new(|_| {}),
            before_force: Arc::new(|_, _, done| done()),
            exit: Arc::default(),
            export: Export::default(),
            let_in: Arc::default(),
            open_calls: OpenCalls::default(),
        }
    }
    /// One command there ends at once when the daemon stops.
    pub(crate) fn limit(&self) -> RunOptions<'_> {
        RunOptions {
            cancelled: Some(&self.exit),
            let_in: Some(&self.let_in),
            ..RunOptions::new(self.deadlines.ssh_ms)
        }
    }
    pub(crate) fn tree(&self) -> String {
        tree_dir(&self.places, self.env.root())
    }
    pub(crate) fn absolute(&self) -> Result<String> {
        Ok(remote_tree_dir(
            &self.env,
            &self.target,
            &self.tree(),
            self.limit(),
        )?)
    }
    pub(crate) fn ensure(&self, who: &str) -> Result<(String, Ensured)> {
        let bundle = read_bundle(&self.cli).ok_or_else(|| {
            format!(
                "{who} needs Squeal's bundle to copy; this daemon runs from {}",
                self.cli.display()
            )
        })?;
        let done = ensure_bundle(
            &self.env,
            &self.target,
            &self.places,
            BUNDLE_VERSION,
            &bundle,
            self.limit(),
        )?;
        Ok((bundle.cli, done))
    }
    pub(crate) fn open(&self, cli: &str, hook: EventHook) -> Result<Channel> {
        let cmd = host_command(
            &self.places,
            BUNDLE_VERSION,
            cli,
            &self.tree(),
            self.runner,
            self.nice,
        );
        Channel::open(
            spawn_ssh(&self.env, &watched(&self.target), &cmd)?,
            self,
            hook,
        )
    }
    fn look(&self, commands: &CommandNeeds) -> Result<CommandsThere> {
        let mut look = ssh_look(&self.env, &self.target, &self.places, self.limit());
        commands_there(commands, &mut look).map_err(|e| match e {
            CommandError::Refusal(s) => Error::RemoteRefusal(s),
            CommandError::Probe(s) => Error::Other(s),
        })
    }
    fn line(&self, text: impl Into<JsString>) {
        let mut line = JsString::from(format!("{}: ", self.target.destination));
        line.push_js(&text.into());
        (self.log)(&line)
    }
}

pub struct RemoteHostOptions {
    pub launch: Launch,
    pub options: Value,
    pub policy: Value,
    pub commands: CommandNeeds,
    pub coverage: Coverage,
    pub coverage_format: Option<ObjectFormat>,
    pub disk_check: Option<Box<dyn FnOnce() -> Result<()> + Send>>,
    pub event: EventHook,
}
impl RemoteHostOptions {
    pub fn new(launch: Launch, options: Value, policy: Value) -> Self {
        Self {
            launch,
            options,
            policy,
            commands: CommandNeeds::default(),
            coverage: Coverage::Off,
            coverage_format: None,
            disk_check: None,
            event: Arc::new(|_| {}),
        }
    }
}
mod run;
pub use run::Run;
