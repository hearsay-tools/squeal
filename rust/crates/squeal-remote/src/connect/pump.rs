use super::{
    BeforeForceHook, Deadlines, Error, EventHook, Result,
    channel::{Outgoing, Pending, State},
    exit::Exit,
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

pub(super) struct Force {
    pub hook: BeforeForceHook,
    pub send: mpsc::Sender<Outgoing>,
}

struct Pump {
    force: Force,
    state: Arc<State>,
    deadlines: Deadlines,
    hook: EventHook,
    pending: HashMap<i64, Pending>,
    input: Vec<u8>,
    written: usize,
    output: Vec<u8>,
    exit: Exit,
    closing: bool,
}

pub(super) fn pump(
    mut child: SshChild,
    recv: mpsc::Receiver<Outgoing>,
    state: Arc<State>,
    deadlines: Deadlines,
    hook: EventHook,
    force: Force,
) {
    let mut pump = Pump {
        force,
        state,
        deadlines,
        hook,
        pending: HashMap::new(),
        input: vec![],
        written: 0,
        output: vec![],
        exit: Exit::default(),
        closing: false,
    };
    let result = pump.drive(&mut child, &recv);
    if let Err(e) = result {
        let error = match e {
            Error::Lost { .. } => e,
            _ => pump.exit.with_tail(e.to_string()),
        };
        pump.state.lose(error);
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
    fn enqueue(&mut self, item: Outgoing) {
        if self.input.is_empty() {
            self.input = item.line.into_bytes();
        } else {
            self.input.extend_from_slice(item.line.as_bytes());
        }
        if let Some((id, pending)) = item.pending {
            self.pending.insert(id, pending);
        }
    }

    fn drive(&mut self, child: &mut SshChild, recv: &mpsc::Receiver<Outgoing>) -> Result<()> {
        nonblocking(child.stdin.as_ref().unwrap())?;
        let mut stdout = child.stdout.take().unwrap();
        nonblocking(&stdout)?;
        let mut stderr = child.stderr.take().unwrap();
        nonblocking(&stderr)?;
        let mut buf = [0; 65536];
        let mut exiting = None;
        loop {
            if self.state.lost().is_some() || self.state.abandon(&mut exiting) {
                return Ok(());
            }
            if self.closing || self.exit.draining() {
                child.stdin.take();
            } else {
                match recv.try_recv() {
                    Ok(item) => self.enqueue(item),
                    Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
                    Err(mpsc::TryRecvError::Empty) => (),
                }
            }
            let runner = self.state.runner.as_str();
            if !self.exit.draining()
                && let Some(error) = self
                    .pending
                    .values()
                    .find_map(|p| p.expiry(self.deadlines, runner))
            {
                return Err(error);
            }
            let err = attempt(stderr.read(&mut buf))?;
            self.exit.append(&buf[..err.unwrap_or_default()]);
            let mut progress = err.is_some_and(|n| n > 0);
            if let Some(stdin) = &mut child.stdin
                && !self.input.is_empty()
            {
                match attempt(stdin.write(&self.input[self.written..])) {
                    Ok(Some(0)) => self.exit.begin(),
                    Err(e) if e.kind() == io::ErrorKind::BrokenPipe => self.exit.begin(),
                    Err(e) => return Err(e.into()),
                    Ok(Some(n)) => {
                        self.written += n;
                        if self.written == self.input.len() {
                            self.input.clear();
                            self.written = 0;
                        }
                        progress = true;
                    }
                    Ok(None) => (),
                }
            }
            let out = attempt(stdout.read(&mut buf))?;
            if let Some(n) = out
                && n > 0
            {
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
            let status = child.try_wait()?;
            if self.closing {
                if status.is_some() {
                    return Ok(());
                }
            } else if self.exit.finished(status, out == Some(0), err == Some(0)) {
                self.state.record_loss(self.exit.reason(runner), status);
                return Ok(());
            }
            if progress {
                continue;
            }
            if self.pending.is_empty()
                && self.input.is_empty()
                && !self.closing
                && !self.exit.draining()
            {
                // A serial planner submits the next closure just after we send
                // its predecessor's reply. Wake on submission, but still poll
                // unsolicited events and child exit on an idle connection.
                match recv.recv_timeout(Duration::from_millis(15)) {
                    Ok(item) => self.enqueue(item),
                    Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
                    Err(mpsc::RecvTimeoutError::Timeout) => (),
                }
            } else {
                thread::sleep(Duration::from_millis(3));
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
                    self.state.lose(lost.clone());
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
                if let Event::BeforeForce { run, env } = event {
                    let line = encode_line(Message::Notice(Notice::Forced(run)))?;
                    let send = self.force.send.clone();
                    let done = Box::new(move || {
                        // A reading may outlive this host. Never forward a
                        // late completion to its replacement.
                        let _ = send.send(Outgoing {
                            line,
                            pending: None,
                        });
                    });
                    (self.force.hook)(run, &env, done);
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
