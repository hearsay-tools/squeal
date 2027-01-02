//! One local runner-host. Only the pump touches the pipes. Each request owns a
//! one-shot reply; events (including beforeForce) can arrive while a call is open.
#[cfg(test)]
mod bundle;
mod channel;
mod launch;
mod marks;
mod pump;
#[cfg(test)]
mod tests;
mod unix;

use std::io;
use std::os::fd::BorrowedFd;
use std::process::Command;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::{Duration, Instant, SystemTime};

use channel::Channel;
pub use launch::Launch;
use marks::Marks;

use crate::{
    Event, HostError, HostRunner, HostStart, HostStarted, Message, Method, Notice,
    RUNNER_HOST_PROTOCOL, encode_line,
};
use squeal_json::{JsString, Value};

pub const BUNDLE_VERSION: &str = env!("SQUEAL_VERSION");
/// The most that a stop takes after the close deadline: `pump::EXIT`, the end
/// of what the runs left, and margin.
pub const AFTER_CLOSE: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, PartialEq)]
pub enum ClientError {
    Invalid(String),
    Rejected(HostError),
    Lost {
        reason: JsString,
        timed_out: bool,
        stderr: String,
    },
    Closed,
}

impl ClientError {
    /// Its text without the protocol's name.
    pub fn why(&self) -> String {
        match self {
            Self::Invalid(s) => s.clone(),
            Self::Rejected(e) => e.message.to_string(),
            Self::Lost { reason, stderr, .. } if !stderr.is_empty() => {
                format!("{reason}: {stderr}")
            }
            Self::Lost { reason, .. } => reason.to_string(),
            Self::Closed => "closed".into(),
        }
    }
}
impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "runner host: {}", self.why())
    }
}
impl std::error::Error for ClientError {}

impl From<io::Error> for ClientError {
    fn from(e: io::Error) -> Self {
        Self::Invalid(e.to_string())
    }
}

impl From<crate::WireError> for ClientError {
    fn from(e: crate::WireError) -> Self {
        Self::Invalid(e.to_string())
    }
}

/// Wakes whoever polls for the answers. Must not block.
pub type Ring = Arc<dyn Fn() + Send + Sync>;
type End = Arc<OnceLock<ClientError>>;
pub type Reply = Result<Value, ClientError>;

pub struct Call {
    id: i64,
    deadline: Instant,
    reply: mpsc::Receiver<Reply>,
    /// The host has answered. What the run left behind is being ended.
    answered: Arc<AtomicBool>,
    end: End,
}

impl Call {
    pub fn id(&self) -> i64 {
        self.id
    }

    pub fn deadline(&self) -> Instant {
        self.deadline
    }

    /// The host kept the deadline, and the reply comes shortly.
    pub fn answered(&self) -> bool {
        self.answered.load(Ordering::Acquire)
    }

    fn timeout(&self) -> ClientError {
        self.end
            .get_or_init(|| ClientError::Lost {
                reason: format!("no reply for #{}", self.id).into(),
                timed_out: true,
                stderr: String::new(),
            })
            .clone()
    }

    fn disconnected(&self) -> ClientError {
        self.end.get().cloned().unwrap_or(ClientError::Closed)
    }

    // Same last-resort guard as wait, even for an engine that only polls.
    pub fn try_take(&self) -> Option<Reply> {
        match self.reply.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(self.disconnected())),
            Err(mpsc::TryRecvError::Empty)
                if self.deadline.elapsed() >= Duration::from_secs(1) && !self.answered() =>
            {
                Some(Err(self.timeout()))
            }
            Err(mpsc::TryRecvError::Empty) => None,
        }
    }

    /// The deadline runs from submission, not from this wait. A run with a
    /// beforeForce hook needs an event consumer sending Notice::Forced too.
    pub fn wait(self) -> Reply {
        // The pump owns the deadline. Keep a last bound on the caller as well,
        // even if the pump is still decoding a very large frame.
        let left = self.deadline.saturating_duration_since(Instant::now());
        match self
            .reply
            .recv_timeout(left.saturating_add(Duration::from_secs(1)))
        {
            Ok(result) => result,
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(self.disconnected()),
            Err(mpsc::RecvTimeoutError::Timeout) if self.answered() => {
                (self.reply.recv()).unwrap_or_else(|_| Err(self.disconnected()))
            }
            Err(mpsc::RecvTimeoutError::Timeout) => Err(self.timeout()),
        }
    }
}

pub enum Cancel {
    Signal,
    Stop,
}

pub struct Client {
    started: HostStarted,
    began: SystemTime,
    events: mpsc::Receiver<Event>,
    channel: Channel,
    marks: Option<Marks>,
}

impl Client {
    /// No peer-supplied identity is returned until both checks have passed.
    pub fn start(
        launch: Launch,
        runner: HostRunner,
        options: Value,
        policy: Value,
        timeout: Duration,
    ) -> Result<Self, ClientError> {
        let marks = Marks::of(&launch, runner);
        let handshake = Self::handshake(runner, options, policy, marks.as_ref());
        let client = Self::open(launch.command(runner)?, handshake, timeout, Call::wait)?;
        Ok(Self { marks, ..client })
    }

    /// Cancellation drops the same channel that owns the handshake. Shutdown
    /// wakes the pump even when the child has never read its first request.
    pub fn start_interruptible(
        launch: Launch,
        runner: HostRunner,
        options: Value,
        policy: Value,
        timeout: Duration,
        stop: &AtomicBool,
    ) -> Result<Self, ClientError> {
        let marks = Marks::of(&launch, runner);
        let command = launch.command(runner)?;
        let handshake = Self::handshake(runner, options, policy, marks.as_ref());
        let client = Self::open_until(command, handshake, timeout, stop)?;
        Ok(Self { marks, ..client })
    }

    /// For a host that another program starts, such as `docker exec`. The
    /// command has pipes for its input, output and errors. What a run leaves
    /// there is out of reach of this process: its owner ends it.
    pub fn start_as(
        command: Command,
        runner: HostRunner,
        options: Value,
        policy: Value,
        timeout: Duration,
        stop: &AtomicBool,
    ) -> Result<Self, ClientError> {
        let handshake = Self::handshake(runner, options, policy, None);
        Self::open_until(command, handshake, timeout, stop)
    }

    fn open_until(
        command: Command,
        handshake: HostStart,
        timeout: Duration,
        stop: &AtomicBool,
    ) -> Result<Self, ClientError> {
        Self::open(command, handshake, timeout, |call| {
            loop {
                if stop.load(Ordering::Acquire) {
                    return Err(ClientError::Closed);
                }
                if let Some(reply) = call.try_take() {
                    return reply;
                }
                if Instant::now() >= call.deadline() {
                    return Err(call.timeout());
                }
                std::thread::park_timeout(Duration::from_millis(5));
            }
        })
    }

    fn handshake(
        runner: HostRunner,
        mut options: Value,
        policy: Value,
        marks: Option<&Marks>,
    ) -> HostStart {
        if let Some(mark) = marks.and_then(Marks::host) {
            marks::tell(&mut options, mark);
        }
        HostStart {
            protocol: RUNNER_HOST_PROTOCOL,
            version: BUNDLE_VERSION.into(),
            runner,
            options,
            policy,
        }
    }

    #[cfg(test)]
    fn connect(
        command: Command,
        handshake: HostStart,
        timeout: Duration,
    ) -> Result<Self, ClientError> {
        Self::open(command, handshake, timeout, Call::wait)
    }

    fn open(
        command: Command,
        handshake: HostStart,
        timeout: Duration,
        wait: impl FnOnce(Call) -> Reply,
    ) -> Result<Self, ClientError> {
        let began = SystemTime::now();
        let (mut channel, events) = Channel::open(command)?;
        let value = wait(channel.submit(handshake.request(1), timeout, None)?)?;
        let started = HostStarted::try_from(&value)?;
        if started.protocol != RUNNER_HOST_PROTOCOL || started.version != BUNDLE_VERSION {
            return Err(ClientError::Invalid(format!(
                "refused Squeal {} (protocol {}), expected {BUNDLE_VERSION} (protocol {RUNNER_HOST_PROTOCOL})",
                started.version, started.protocol
            )));
        }
        Ok(Self {
            started,
            began,
            events,
            channel,
            marks: None,
        })
    }

    pub fn started(&self) -> &HostStarted {
        &self.started
    }
    /// Before the process was there, so it has read nothing that is older.
    pub fn began(&self) -> SystemTime {
        self.began
    }
    pub fn events(&self) -> &mpsc::Receiver<Event> {
        &self.events
    }
    pub fn lost(&self) -> Option<&ClientError> {
        self.channel.end.get()
    }

    /// From now on `ring` is called after each answer has arrived, and once the
    /// host has ended. Only the first one counts. Events do not ring.
    pub fn on_answer(&self, ring: Ring) {
        let _ = self.channel.ring.set(ring);
    }

    /// Readable once `lost` answers.
    pub fn ended(&self) -> BorrowedFd<'_> {
        self.channel.ended()
    }

    /// Submit without waiting for earlier calls. A missed deadline loses the host.
    pub fn request(
        &mut self,
        method: Method,
        args: Vec<Value>,
        timeout: Duration,
    ) -> Result<Call, ClientError> {
        if matches!(method, Method::Start | Method::Close) {
            return Err(ClientError::Invalid("use Client::start or close".into()));
        }
        self.channel.request(method, args, timeout, None)
    }

    /// A run, and the end of what its tests leave running, before its answer.
    pub(crate) fn request_run(
        &mut self,
        files: Value,
        mut options: Value,
        timeout: Duration,
    ) -> Result<Call, ClientError> {
        let mark = self.marks.as_ref().map(|m| m.run(&options));
        if let Some(mark) = &mark {
            marks::tell(&mut options, mark);
        }
        let args = vec![files, options];
        self.channel.request(Method::Run, args, timeout, mark)
    }

    pub fn notice(&self, notice: Notice) -> Result<(), ClientError> {
        self.channel
            .send(encode_line(Message::Notice(notice))?, None)
    }

    /// The acknowledgement and the run's (possibly partial) report are distinct replies.
    pub fn cancel(
        &mut self,
        run: i64,
        which: Cancel,
        reason: Option<JsString>,
        timeout: Duration,
    ) -> Result<Call, ClientError> {
        let mode = match which {
            Cancel::Signal => "signal",
            Cancel::Stop => "stop",
        };
        let mut args = vec![run.into(), mode.into()];
        args.extend(reason.map(Value::String));
        self.request(Method::Cancel, args, timeout)
    }

    /// Wait for the close reply, then at most another `timeout` for the process.
    pub fn close(mut self, timeout: Duration) -> Result<(), ClientError> {
        self.try_close(timeout, None)
    }

    /// Retiring a local host needs proof of exit even if Close timed out.
    /// The reply and exit share a deadline. Reaping starts after it.
    pub(crate) fn shutdown(mut self, budget: Duration) -> Result<Option<String>, ClientError> {
        if budget.is_zero() {
            return self.channel.stop(AFTER_CLOSE).map(|()| None);
        }
        match self.try_close(budget, Some(Instant::now())) {
            Err(ClientError::Lost {
                timed_out: true, ..
            }) => self.channel.stop(AFTER_CLOSE).map(|()| None),
            Ok(()) => Ok(unix::leftover(self.started.host.pid)),
            Err(e) => Err(e),
        }
    }

    fn try_close(&mut self, timeout: Duration, start: Option<Instant>) -> Result<(), ClientError> {
        self.channel
            .request(Method::Close, vec![], timeout, None)?
            .wait()?;
        let left = start.map_or(timeout, |s| timeout.saturating_sub(s.elapsed()));
        match self.channel.done.recv_timeout(left) {
            Ok(Err(left)) => Err(ClientError::Invalid(left)),
            Ok(Ok(())) => match self.lost() {
                Some(ClientError::Closed) => Ok(()),
                other => Err(other.cloned().unwrap_or(ClientError::Closed)),
            },
            Err(_) => Err(self
                .channel
                .end
                .get_or_init(|| ClientError::Lost {
                    reason: "did not exit after close".into(),
                    timed_out: true,
                    stderr: String::new(),
                })
                .clone()),
        }
    }
}
