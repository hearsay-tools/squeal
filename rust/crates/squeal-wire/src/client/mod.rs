//! One local runner-host. Only the pump touches the pipes. Each request owns a
//! one-shot reply; events (including beforeForce) can arrive while a call is open.
mod pump;
mod unix;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, OnceLock, mpsc};
use std::time::{Duration, Instant};

use crate::{
    Event, HostError, HostRunner, HostStart, HostStarted, Message, Method, Notice,
    RUNNER_HOST_PROTOCOL, encode_line,
};
use squeal_json::{JsString, Value};

pub const BUNDLE_VERSION: &str = env!("SQUEAL_VERSION");

/// Absolute paths. `env` replaces, never extends, the daemon environment.
pub struct Launch {
    pub program: PathBuf,
    pub cli: PathBuf,
    pub cwd: PathBuf,
    pub temp: PathBuf,
    pub env: BTreeMap<OsString, OsString>,
}

impl Launch {
    fn command(self, runner: HostRunner) -> Result<Command, ClientError> {
        for path in [&self.program, &self.cli, &self.cwd, &self.temp] {
            if !path.is_absolute() {
                return Err(ClientError::Invalid(format!(
                    "expected absolute path: {}",
                    path.display()
                )));
            }
        }
        let mut cmd = Command::new(self.program);
        cmd.arg("--disable-warning=ExperimentalWarning")
            .arg(self.cli)
            .arg("runner-host")
            .arg(&self.cwd)
            .arg("--runner")
            .arg(runner.as_str())
            .current_dir(self.cwd)
            .env_clear()
            .envs(self.env)
            .env("TMPDIR", &self.temp)
            .env("TEMP", &self.temp)
            .env("TMP", &self.temp)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        Ok(cmd)
    }
}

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

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "runner host: ")?;
        match self {
            Self::Invalid(s) => f.write_str(s),
            Self::Rejected(e) => write!(f, "{}", e.message),
            Self::Lost { reason, stderr, .. } if !stderr.is_empty() => {
                write!(f, "{reason}: {stderr}")
            }
            Self::Lost { reason, .. } => write!(f, "{reason}"),
            Self::Closed => f.write_str("closed"),
        }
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

type End = Arc<OnceLock<ClientError>>;
type Reply = Result<Value, ClientError>;

pub struct Call {
    id: i64,
    reply: mpsc::Receiver<Reply>,
    end: End,
}

impl Call {
    pub fn id(&self) -> i64 {
        self.id
    }

    /// The deadline runs from submission, not from this wait. A run with a
    /// beforeForce hook needs an event consumer sending Notice::Forced too.
    pub fn wait(self) -> Reply {
        self.reply
            .recv()
            .unwrap_or_else(|_| Err(self.end.get().cloned().unwrap_or(ClientError::Closed)))
    }
}

pub enum Cancel {
    Signal,
    Stop,
}

pub struct Client {
    started: HostStarted,
    events: mpsc::Receiver<Event>,
    channel: Channel,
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
        let handshake = HostStart {
            protocol: RUNNER_HOST_PROTOCOL,
            version: BUNDLE_VERSION.into(),
            runner,
            options,
            policy,
        };
        let (mut channel, events) = Channel::open(launch.command(runner)?)?;
        let value = channel.submit(handshake.request(1), timeout)?.wait()?;
        let started = HostStarted::try_from(&value)?;
        if started.protocol != RUNNER_HOST_PROTOCOL || started.version != BUNDLE_VERSION {
            return Err(ClientError::Invalid(format!(
                "refused Squeal {} (protocol {}), expected {BUNDLE_VERSION} (protocol {RUNNER_HOST_PROTOCOL})",
                started.version, started.protocol
            )));
        }
        Ok(Self {
            started,
            events,
            channel,
        })
    }

    pub fn started(&self) -> &HostStarted {
        &self.started
    }
    pub fn events(&self) -> &mpsc::Receiver<Event> {
        &self.events
    }
    pub fn lost(&self) -> Option<&ClientError> {
        self.channel.end.get()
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
        self.channel.request(method, args, timeout)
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
        self.channel
            .request(Method::Close, vec![], timeout)?
            .wait()?;
        match self.channel.done.recv_timeout(timeout) {
            Ok(()) => match self.lost() {
                Some(ClientError::Closed) => Ok(()),
                other => Err(other.cloned().unwrap_or(ClientError::Closed)),
            },
            Err(_) => Err(ClientError::Lost {
                reason: "did not exit after close".into(),
                timed_out: true,
                stderr: String::new(),
            }),
        }
    }
}

struct Channel {
    next: i64,
    queue: mpsc::Sender<pump::Outbound>,
    wake: UnixStream,
    end: End,
    done: mpsc::Receiver<()>,
}

impl Channel {
    fn open(command: Command) -> Result<(Self, mpsc::Receiver<Event>), ClientError> {
        let (queue, input) = mpsc::channel();
        let (events, output) = mpsc::channel();
        let (finished, done) = mpsc::channel();
        let (wake, reader) = UnixStream::pair()?;
        wake.set_nonblocking(true)?;
        reader.set_nonblocking(true)?;
        let end = End::default();
        let terminal = end.clone();
        let host = pump::Host::spawn(command, reader, events)?;
        std::thread::Builder::new()
            .name("runner-host".into())
            .spawn(move || {
                host.run(input, terminal);
                let _ = finished.send(());
            })?;
        Ok((
            Self {
                next: 1,
                queue,
                wake,
                end,
                done,
            },
            output,
        ))
    }

    fn request(
        &mut self,
        method: Method,
        args: Vec<Value>,
        timeout: Duration,
    ) -> Result<Call, ClientError> {
        self.submit(
            Message::Request {
                id: self.next,
                method,
                args,
            },
            timeout,
        )
    }

    fn submit(&mut self, message: Message, timeout: Duration) -> Result<Call, ClientError> {
        let Message::Request { id, method, .. } = message else {
            unreachable!()
        };
        let deadline = Instant::now()
            .checked_add(timeout)
            .ok_or_else(|| ClientError::Invalid("deadline overflow".into()))?;
        let (send, reply) = mpsc::channel();
        self.send(
            encode_line(message)?,
            Some(pump::Pending {
                id,
                method,
                deadline,
                send,
            }),
        )?;
        self.next += 1;
        Ok(Call {
            id,
            reply,
            end: self.end.clone(),
        })
    }

    fn send(&self, line: String, pending: Option<pump::Pending>) -> Result<(), ClientError> {
        if let Some(end) = self.end.get() {
            return Err(end.clone());
        }
        let closed = || self.end.get().cloned().unwrap_or(ClientError::Closed);
        self.queue.send((line, pending)).map_err(|_| closed())?;
        // A full wake socket already wakes poll. It carries no message data.
        match (&self.wake).write(&[1]) {
            Err(e) if e.kind() != io::ErrorKind::WouldBlock => Err(closed()),
            _ => Ok(()),
        }
    }
}

impl Drop for Channel {
    fn drop(&mut self) {
        let _ = self.wake.shutdown(std::net::Shutdown::Both);
        let _ = self.done.recv_timeout(Duration::from_secs(1));
    }
}
