//! Private, development-only clone transport. See NOTES.md for the service boundary.

mod owner;
mod sys;

use crate::{VERSION, scratch::Scratch};
use squeal_json::{Value, array};
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering::SeqCst},
};
use std::thread::{self, JoinHandle};
use std::time::Instant;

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

pub trait Handler: Send + Sync + 'static {}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

fn check(end: Instant) -> io::Result<()> {
    if Instant::now() >= end {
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

fn frame(value: &Value) -> Vec<u8> {
    let text = squeal_json::to_string(value);
    let mut frame = (text.len() as u32).to_be_bytes().to_vec();
    frame.extend_from_slice(text.as_bytes());
    frame
}

fn read_frame(stream: &mut UnixStream, max: usize, end: Instant) -> io::Result<Value> {
    let mut read = |mut out: &mut [u8]| -> io::Result<()> {
        while !out.is_empty() {
            check(end)?;
            match stream.read(out) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => out = &mut out[n..],
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    sys::poll(&mut [sys::interest(stream, libc::POLLIN)], Some(end))?
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    };
    let mut header = [0; 4];
    read(&mut header)?;
    let len = u32::from_be_bytes(header) as usize;
    if len == 0 || len > max {
        return Err(invalid());
    }
    let mut body = vec![0; len];
    read(&mut body)?;
    let result = squeal_json::parse(std::str::from_utf8(&body).map_err(|_| invalid())?)
        .map_err(|_| invalid())?;
    check(end)?;
    Ok(result)
}

pub struct Server<'a> {
    owner: owner::Owner<'a>,
    state: Arc<AtomicU8>,
    stop: UnixStream,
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
        let greetings = [0, 1, 2].map(|s| frame(&greeting(scratch.clone_id(), &incarnation, s)));
        let phase = state.clone();
        let thread = thread::Builder::new()
            .name("clone-desk".into())
            .spawn(move || {
                let _handler = handler;
                listener.set_nonblocking(true)?;
                loop {
                    let mut fds = [
                        sys::interest(&wake, libc::POLLIN),
                        sys::interest(&listener, libc::POLLIN),
                    ];
                    sys::poll(&mut fds, None)?;
                    if fds[0].revents != 0 {
                        return Ok(());
                    }
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            if stream.set_nonblocking(true).is_ok() {
                                let _ = stream.write_all(&greetings[phase.load(SeqCst) as usize]);
                            }
                        }
                        Err(e)
                            if matches!(
                                e.kind(),
                                io::ErrorKind::Interrupted
                                    | io::ErrorKind::WouldBlock
                                    | io::ErrorKind::ConnectionAborted
                            ) => {}
                        Err(e) => return Err(e),
                    }
                }
            })
            .inspect_err(|_| {
                let _ = owner.remove();
            })?;
        Ok(Self {
            owner,
            state,
            stop,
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
    pub fn close(mut self) -> io::Result<()> {
        self.finish()
    }
    fn finish(&mut self) -> io::Result<()> {
        let Some(thread) = self.thread.take() else {
            return Ok(());
        };
        self.stopping();
        let _ = self.stop.shutdown(std::net::Shutdown::Both);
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
