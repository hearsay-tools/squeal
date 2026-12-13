//! Private, development-only clone transport. See NOTES.md for the service boundary.

mod desk;
mod message;
mod owner;
mod sys;
mod transport;

use crate::{VERSION, scratch::Scratch};
use squeal_json::{Value, array};
use std::fs::File;
use std::io::{self, Read};
use std::os::unix::net::UnixStream;
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering::SeqCst},
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Maximum budget for a probe or call, including connect and transfer.
pub const MAX_WAIT: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lifecycle {
    Starting,
    Ready,
    Stopping,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pong {
    pub version: String,
    pub clone_id: String,
    pub incarnation: String,
    pub lifecycle: Lifecycle,
}

use squeal_store::repos::TestFileRef;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;
use transport::read_frame;

/// Explicit session inputs. Never derive Debug or include these in diagnostics.
#[derive(PartialEq, Eq)]
pub struct Settings {
    pub root: PathBuf,
    pub home: PathBuf,
    pub git: PathBuf,
    pub node: PathBuf,
    pub bundle: PathBuf,
    pub env: BTreeMap<OsString, OsString>,
}

/// One request per connection. `files` opts in to individual observations.
pub enum Request {
    Register {
        settings: Settings,
        replace: bool,
    },
    Status {
        root: PathBuf,
        files: bool,
    },
    Refresh {
        root: PathBuf,
        files: bool,
    },
    Run {
        root: PathBuf,
        files: Vec<TestFileRef>,
        promote_ms: u32,
    },
    Unregister {
        root: PathBuf,
    },
    Stats,
    Shutdown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    Busy,
    Unavailable,
    Invalid,
    NotRegistered,
    Conflict,
    TooLarge,
    Failed,
}

/// A service-owned, non-secret object or a closed error code. No error text on the wire.
pub type Reply = Result<Value, Refusal>;

pub trait Handler: Send + Sync + 'static {
    /// Check the deadline again before mutation. No waiting on another root's start.
    fn handle(&self, request: Request, deadline: Instant) -> Reply;
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn check(end: Instant) -> io::Result<()> {
    let remaining = end.saturating_duration_since(Instant::now());
    if remaining > MAX_WAIT {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if remaining.is_zero() {
        return Err(io::ErrorKind::TimedOut.into());
    }
    Ok(())
}

fn greeting(clone_id: &str, incarnation: &str, state: u8) -> Value {
    array![
        1,
        VERSION,
        clone_id,
        incarnation,
        match state {
            0 => "starting",
            1 => "ready",
            _ => "stopping",
        }
    ]
}

fn open(scratch: &Scratch, deadline: Instant) -> io::Result<(UnixStream, Pong)> {
    check(deadline)?;
    let path = scratch.socket().map_err(io::Error::other)?;
    check(deadline)?;
    let mut stream = sys::connect(&path)?;
    let hello = read_frame(&mut stream, 512, deadline)?;
    let Some([v, version, id, incarnation, lifecycle]) = hello.as_array().map(Vec::as_slice) else {
        return Err(invalid());
    };
    let token = incarnation.as_str().ok_or_else(invalid)?;
    if *v != 1
        || version != &VERSION
        || id != &scratch.clone_id()
        || token.len() != 32
        || !token.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err(invalid());
    }
    let lifecycle = match lifecycle.as_str() {
        Some("starting") => Lifecycle::Starting,
        Some("ready") => Lifecycle::Ready,
        Some("stopping") => Lifecycle::Stopping,
        _ => return Err(invalid()),
    };
    Ok((
        stream,
        Pong {
            version: VERSION.into(),
            clone_id: scratch.clone_id().into(),
            incarnation: token.into(),
            lifecycle,
        },
    ))
}

/// Returns a validated greeting only. Timeout and malformed replies are not absence.
pub fn ping(scratch: &Scratch, deadline: Instant) -> io::Result<Pong> {
    open(scratch, deadline).map(|(_, pong)| pong)
}

/// A validated server refusal is distinct from transport loss (outcome unknown).
pub fn call(
    scratch: &Scratch,
    owner: &Pong,
    request: &Request,
    deadline: Instant,
) -> io::Result<Reply> {
    check(deadline)?;
    let data = request
        .packet(scratch.clone_id(), &owner.incarnation, deadline)
        .map_err(|e| {
            if e.kind() == io::ErrorKind::InvalidData {
                io::ErrorKind::InvalidInput.into()
            } else {
                e
            }
        })?;
    let (mut stream, current) = open(scratch, deadline)?;
    if current.incarnation != owner.incarnation
        || current.version != owner.version
        || current.clone_id != owner.clone_id
    {
        return Err(invalid());
    }
    if current.lifecycle != Lifecycle::Ready {
        return Ok(Err(Refusal::Unavailable));
    }
    transport::write(&mut stream, &data, deadline)?;
    message::reply(
        &current.incarnation,
        read_frame(&mut stream, transport::MAX_REPLY, deadline)?,
    )
}

pub struct Server<'a> {
    owner: owner::Owner<'a>,
    state: Arc<AtomicU8>,
    stop: Option<UnixStream>,
    thread: Option<JoinHandle<io::Result<()>>>,
    incarnation: String,
}

impl<'a> Server<'a> {
    pub fn bind(
        scratch: &'a Scratch,
        lifetime: &'a File,
        handler: Arc<impl Handler>,
    ) -> io::Result<Self> {
        let mut random = [0; 16];
        File::open("/dev/urandom")?.read_exact(&mut random)?;
        let incarnation = format!("{:032x}", u128::from_be_bytes(random));
        let state = Arc::new(AtomicU8::new(0));
        let (stop, wake) = UnixStream::pair()?;
        let (owner, listener) = owner::Owner::bind(scratch, lifetime)?;
        let desk = desk::Desk::new(state.clone(), scratch.clone_id(), &incarnation, handler);
        let thread = thread::Builder::new()
            .name("clone-desk".into())
            .spawn(move || desk.serve(listener, wake))
            .inspect_err(|_| {
                let _ = owner.remove();
            })?;
        Ok(Self {
            owner,
            state,
            stop: Some(stop),
            thread: Some(thread),
            incarnation,
        })
    }
    pub fn incarnation(&self) -> &str {
        &self.incarnation
    }
    pub fn ready(&self) {
        let _ = self.state.compare_exchange(0, 1, SeqCst, SeqCst);
    }
    pub fn stopping(&self) {
        self.state.store(2, SeqCst);
    }
    pub fn lifecycle(&self) -> Lifecycle {
        match self.state.load(SeqCst) {
            0 => Lifecycle::Starting,
            1 => Lifecycle::Ready,
            _ => Lifecycle::Stopping,
        }
    }
    pub fn finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
    pub fn close(mut self) -> io::Result<()> {
        self.finish()
    }
    fn finish(&mut self) -> io::Result<()> {
        let Some(thread) = self.thread.take() else {
            return Ok(());
        };
        self.stopping();
        drop(self.stop.take());
        let result = thread
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("clone desk failed")));
        result.and(self.owner.remove())
    }
}
impl Drop for Server<'_> {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}
