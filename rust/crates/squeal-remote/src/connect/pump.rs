use super::{
    Deadlines, Error, EventHook, Result,
    channel::{Outgoing, Pending, State},
};
use crate::ssh::SshChild;
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
use squeal_wire::{Event, LineReader, MARKER, Message, Method, Notice, WireError, encode_line};
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    os::fd::AsFd,
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

struct Pump {
    state: Arc<State>,
    deadlines: Deadlines,
    hook: EventHook,
    pending: HashMap<i64, Pending>,
    input: Vec<u8>,
    written: usize,
    output: Vec<u8>,
    tail: Vec<u8>,
    closing: bool,
}

pub(super) fn pump(
    mut child: SshChild,
    recv: mpsc::Receiver<Outgoing>,
    state: Arc<State>,
    deadlines: Deadlines,
    hook: EventHook,
) {
    let mut pump = Pump {
        state,
        deadlines,
        hook,
        pending: HashMap::new(),
        input: vec![],
        written: 0,
        output: vec![],
        tail: vec![],
        closing: false,
    };
    let result = pump.drive(&mut child, &recv);
    if let Err(e) = result {
        let error = match e {
            Error::Lost { .. } => e,
            _ => {
                let diag = String::from_utf8_lossy(&pump.tail);
                let tail = diag.trim();
                Error::lost(if tail.is_empty() {
                    e.to_string()
                } else {
                    format!("{e}: {tail}")
                })
            }
        };
        pump.state.lost.get_or_init(|| error);
    }
    // Drop all pending senders *after* publishing the cause of the loss.
    drop(pump);
    drop(recv);
}
fn nonblocking(fd: &impl AsFd) -> io::Result<()> {
    Ok(fcntl_setfl(fd, fcntl_getfl(fd)? | OFlags::NONBLOCK)?)
}
fn attempt(result: io::Result<usize>) -> io::Result<Option<usize>> {
    match result {
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
            ) =>
        {
            Ok(None)
        }
        other => other.map(Some),
    }
}
impl Pump {
    fn drive(&mut self, child: &mut SshChild, recv: &mpsc::Receiver<Outgoing>) -> Result<()> {
        nonblocking(child.stdin.as_ref().unwrap())?;
        let mut stdout = child.stdout.take().unwrap();
        nonblocking(&stdout)?;
        let mut stderr = child.stderr.take().unwrap();
        nonblocking(&stderr)?;
        let mut buf = [0; 65536];
        loop {
            if self.state.lost.get().is_some() {
                return Ok(());
            }
            if self.closing {
                child.stdin.take();
            } else {
                match recv.try_recv() {
                    Ok(item) => {
                        if self.input.is_empty() {
                            self.input = item.line.into_bytes()
                        } else {
                            self.input.extend_from_slice(item.line.as_bytes())
                        }
                        if let Some((id, pending)) = item.pending {
                            self.pending.insert(id, pending);
                        }
                    }
                    Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
                    Err(mpsc::TryRecvError::Empty) => (),
                }
            }
            if let Some(error) = self.pending.values().find_map(|p| p.expiry(self.deadlines)) {
                return Err(error);
            }
            let err = attempt(stderr.read(&mut buf))?.unwrap_or_default();
            self.tail.extend_from_slice(&buf[..err]);
            self.tail.drain(..self.tail.len().saturating_sub(16384));
            let mut progress = err > 0;
            if !self.closing
                && !self.input.is_empty()
                && let Some(n) = attempt(
                    child
                        .stdin
                        .as_mut()
                        .unwrap()
                        .write(&self.input[self.written..]),
                )?
            {
                if n == 0 {
                    return Err("runner host closed its input".into());
                }
                self.written += n;
                if self.written == self.input.len() {
                    self.input.clear();
                    self.written = 0;
                }
                progress = true;
            }
            match attempt(stdout.read(&mut buf))? {
                Some(0) if !self.closing => return Err("runner host closed stdout".into()),
                Some(n) if n > 0 => {
                    for part in buf[..n].split_inclusive(|&b| b == b'\n') {
                        self.output.extend_from_slice(part);
                        if part.ends_with(b"\n") {
                            for message in decode(&self.output)? {
                                self.receive(message)?;
                            }
                            self.output.clear();
                        }
                    }
                    progress = true;
                }
                _ => {
                    if let Some(status) = child.try_wait()? {
                        return if self.closing {
                            Ok(())
                        } else {
                            Err(format!("runner host exited ({status})").into())
                        };
                    }
                }
            }
            if !progress {
                thread::sleep(Duration::from_millis(
                    if self.pending.is_empty() && !self.closing {
                        15
                    } else {
                        3
                    },
                ));
            }
        }
    }
    fn receive(&mut self, message: Message) -> Result<()> {
        match message {
            Message::Reply { id, result } => {
                let Some(call) = self.pending.remove(&id) else {
                    return Ok(());
                };
                if let Err(e) = &result
                    && e.ends
                {
                    let lost = Error::lost(e.message.clone());
                    self.state.lost.get_or_init(|| lost.clone());
                    return Err(lost);
                }
                self.closing |= call.method == Method::Close;
                let _ = call
                    .answer
                    .send(result.map_err(|e| Error::Rejected(e.message)));
            }
            Message::Event(event) => {
                if let Event::Alive(run) | Event::FileEnded { run, .. } = &event
                    && let Some(p) = self.pending.get_mut(run)
                {
                    p.last_alive = Instant::now();
                    if matches!(event, Event::FileEnded { .. }) {
                        p.last_progress = p.last_alive;
                    }
                }
                self.state.event(&event);
                (self.hook)(&event);
                if let Event::BeforeForce { run, .. } = event {
                    self.input
                        .extend(encode_line(Message::Notice(Notice::Forced(run)))?.as_bytes());
                }
            }
            _ => return Err("unexpected runner host request".into()),
        }
        Ok(())
    }
}

// The wire codec checks nesting and envelopes. A peer can spell a JS
// integer as 1.0 or 1e0; canonicalize only on that codec's field rejection.
fn decode(line: &[u8]) -> std::result::Result<Vec<Message>, WireError> {
    let result = LineReader::default().push(line);
    if let Err(WireError::Invalid(_)) = result
        && let Some(index) = line
            .windows(MARKER.len())
            .position(|w| w == MARKER.as_bytes())
    {
        let text = std::str::from_utf8(&line[index + MARKER.len()..]).map_err(WireError::Utf8)?;
        let value = squeal_json::parse(text).map_err(WireError::Json)?;
        return LineReader::default().push(format!("{MARKER}{value}\n").as_bytes());
    }
    result
}
