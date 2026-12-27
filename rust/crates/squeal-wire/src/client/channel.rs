//! Submit whole lines in order. A wake byte interrupts poll, even when the host
//! stopped reading stdin. The bytes do not carry the commands themselves.
use std::io::{self, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::process::Command;
use std::sync::{Arc, OnceLock, mpsc};
use std::time::{Duration, Instant};

use super::{Call, ClientError, End, Event, Message, Method, Ring, Value, encode_line, pump};
use crate::leftovers::Mark;

pub(super) const EVENT_CAPACITY: usize = 1024;

pub(super) struct Channel {
    next: i64,
    queue: mpsc::Sender<pump::Outbound>,
    wake: UnixStream,
    pub end: End,
    /// Called after each answer, and at the end.
    pub ring: Arc<OnceLock<Ring>>,
    pub done: mpsc::Receiver<Result<(), String>>,
}

impl Channel {
    pub fn open(command: Command) -> Result<(Self, mpsc::Receiver<Event>), ClientError> {
        let (queue, input) = mpsc::channel();
        let (events, output) = mpsc::sync_channel(EVENT_CAPACITY);
        let (finished, done) = mpsc::channel();
        let (wake, reader) = UnixStream::pair()?;
        wake.set_nonblocking(true)?;
        reader.set_nonblocking(true)?;
        let end = End::default();
        let terminal = end.clone();
        let mut host = pump::Host::spawn(command, reader, events)?;
        let ring = Arc::<OnceLock<Ring>>::default();
        host.ring = ring.clone();
        std::thread::Builder::new()
            .name("runner-host".into())
            .spawn(move || {
                let _ = finished.send(host.run(input, terminal));
            })?;
        Ok((
            Self {
                next: 1,
                queue,
                wake,
                end,
                ring,
                done,
            },
            output,
        ))
    }

    /// Readable once `end` is set: the pump holds the other side until then
    /// and never writes.
    pub fn ended(&self) -> BorrowedFd<'_> {
        self.wake.as_fd()
    }

    pub fn request(
        &mut self,
        method: Method,
        args: Vec<Value>,
        timeout: Duration,
        mark: Option<Mark>,
    ) -> Result<Call, ClientError> {
        self.submit(
            Message::Request {
                id: self.next,
                method,
                args,
            },
            timeout,
            mark,
        )
    }

    pub fn submit(
        &mut self,
        message: Message,
        timeout: Duration,
        mark: Option<Mark>,
    ) -> Result<Call, ClientError> {
        let Message::Request { id, method, .. } = message else {
            unreachable!()
        };
        let deadline = Instant::now()
            .checked_add(timeout)
            .ok_or_else(|| ClientError::Invalid("deadline overflow".into()))?;
        let (send, reply) = mpsc::channel();
        let answered = Arc::default();
        self.send(
            encode_line(message)?,
            Some(pump::Pending {
                id,
                method,
                deadline,
                send,
                answered: Arc::clone(&answered),
                mark,
            }),
        )?;
        self.next += 1;
        Ok(Call {
            id,
            deadline,
            reply,
            answered,
            end: self.end.clone(),
        })
    }

    pub fn send(&self, line: String, pending: Option<pump::Pending>) -> Result<(), ClientError> {
        if let Some(end) = self.end.get() {
            return Err(end.clone());
        }
        let closed = || self.end.get().cloned().unwrap_or(ClientError::Closed);
        self.queue.send((line, pending)).map_err(|_| closed())?;
        // A full wake socket already wakes poll. It carries no message data.
        match (&self.wake).write(&[1]) {
            Err(e)
                if !matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                Err(closed())
            }
            _ => Ok(()),
        }
    }
    pub fn stop(&self, limit: Duration) -> Result<(), ClientError> {
        let _ = self.wake.shutdown(std::net::Shutdown::Both);
        self.done
            .recv_timeout(limit)
            .unwrap_or_else(|_| Err("could not confirm host exit".into()))
            .map_err(ClientError::Invalid)
    }
}

impl Drop for Channel {
    fn drop(&mut self) {
        let _ = self.stop(Duration::from_secs(1));
    }
}
