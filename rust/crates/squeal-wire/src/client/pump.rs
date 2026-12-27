use std::collections::{HashMap, VecDeque};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TrySendError};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[cfg(test)]
mod deadlines;

use super::{ClientError, End, Event, Message, Method, Reply, Ring, unix};
use crate::LineReader;
use crate::leftovers::{self, Mark};

const DRAIN: Duration = Duration::from_millis(200);
/// For what was killed and has not begun to exit.
const EXIT: Duration = Duration::from_secs(2);
// The tree, the reaper, the end of what the runs left, and the two proofs.
const _: () = assert!(
    super::AFTER_CLOSE.as_millis()
        >= 3 * DRAIN.as_millis() + leftovers::IN_A_HURRY.as_millis() + EXIT.as_millis() + 500
);
// channel.ts keeps the last 2,000 UTF-16 units. Bound the raw bytes too,
// leaving room for a partial multibyte character at the start of the buffer.
const TAIL: usize = 2_000;

pub(super) struct Pending {
    pub id: i64,
    pub method: Method,
    pub deadline: Instant,
    pub send: Sender<Reply>,
    pub answered: Arc<AtomicBool>,
    /// Of a run whose leftovers are ended before its caller hears of it.
    pub mark: Option<Mark>,
}

impl Pending {
    /// First the reply, then the ring: who wakes finds it.
    fn reply(self, reply: Reply, ring: &OnceLock<Ring>) {
        let _ = self.send.send(reply);
        knock(ring);
    }
}
fn knock(ring: &OnceLock<Ring>) {
    if let Some(ring) = ring.get() {
        ring();
    }
}

pub(super) type Outbound = (String, Option<Pending>);

pub(super) struct Host {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    stdout: Option<ChildStdout>,
    stderr: Option<ChildStderr>,
    wake: UnixStream,
    events: SyncSender<Event>,
    pub ring: Arc<OnceLock<Ring>>,
    pending: HashMap<i64, Pending>,
    lines: LineReader,
    tail: Vec<u8>,
    closing: bool,
    status: Option<ExitStatus>,
    /// The ends of runs that have answered, and the word to be quick about it.
    sweeps: Vec<JoinHandle<()>>,
    hurry: Arc<AtomicBool>,
    #[cfg(test)]
    decoded_at: Option<Box<dyn Fn() -> Instant + Send>>,
}

impl Host {
    pub fn spawn(
        mut command: Command,
        wake: UnixStream,
        events: SyncSender<Event>,
    ) -> io::Result<Self> {
        let mut child = command.process_group(0).spawn().map_err(|error| {
            io::Error::new(
                error.kind(),
                format!(
                    "launch {:?} in {:?}: {error}",
                    command.get_program(),
                    command.get_current_dir()
                ),
            )
        })?;
        crate::memory::ends_before_us(child.id());
        let host = Self {
            stdin: child.stdin.take(),
            stdout: child.stdout.take(),
            stderr: child.stderr.take(),
            child: Some(child),
            wake,
            events,
            ring: Arc::default(),
            pending: HashMap::new(),
            lines: LineReader::default(),
            tail: vec![],
            closing: false,
            status: None,
            sweeps: vec![],
            hurry: Arc::default(),
            #[cfg(test)]
            decoded_at: None,
        };
        unix::nonblocking(host.stdin.as_ref().unwrap())?;
        unix::nonblocking(host.stdout.as_ref().unwrap())?;
        unix::nonblocking(host.stderr.as_ref().unwrap())?;
        Ok(host)
    }

    /// An error names what still runs, or says why nobody can know.
    pub fn run(mut self, input: Receiver<Outbound>, end: End) -> Result<(), String> {
        let reason = match self.drive(&input, &end) {
            Ok(()) => ClientError::Closed,
            Err(ClientError::Invalid(reason)) => self.lost(reason, false),
            Err(e) => e,
        };
        // Publish the one terminal reason before dropping ANY unresolved sender,
        // including requests still in the queue racing an exit.
        let _ = end.set(reason);
        let cut: Vec<_> = self.pending.drain().filter_map(|(_, p)| p.mark).collect();
        drop(input);
        knock(&self.ring);
        self.finish(&cut)
    }

    fn lost(&self, reason: impl Into<squeal_json::JsString>, timed_out: bool) -> ClientError {
        let units: Vec<_> = String::from_utf8_lossy(&self.tail).encode_utf16().collect();
        let tail = &units[units.len().saturating_sub(TAIL)..];
        ClientError::Lost {
            reason: reason.into(),
            timed_out,
            stderr: String::from_utf16_lossy(tail).trim().to_owned(),
        }
    }

    fn drive(&mut self, input: &Receiver<Outbound>, end: &End) -> Result<(), ClientError> {
        let mut writes = VecDeque::new();
        let mut offset = 0;
        let mut drain = None;
        loop {
            // Bound every turn, even if a pipe or producer never goes quiet.
            if end.get().is_some() || read(&mut self.wake, &mut [0; 1024])? == Some(0) {
                return Ok(());
            }
            for (line, call) in input.try_iter().take(1024) {
                if let Some(call) = call {
                    self.pending.insert(call.id, call);
                }
                writes.push_back(line);
            }
            if self.status.is_none() {
                self.status = self.child.as_mut().unwrap().try_wait()?;
            }
            self.stderr()?;
            let checked = Instant::now();
            let wait = self.remaining(end, Instant::now)?;
            self.stdout(end)?;
            let mut wait = wait.saturating_sub(checked.elapsed());
            if let Some(status) = self.status {
                if self.stdout.is_none() && self.stderr.is_none() {
                    return self.exited(status);
                }
            } else if let (Some(stdin), Some(line)) = (&mut self.stdin, writes.front()) {
                match stdin.write(&line.as_bytes()[offset..]) {
                    Ok(0) => {
                        self.stdin.take();
                    }
                    Ok(n) => {
                        offset += n;
                        if offset == line.len() {
                            offset = 0;
                            writes.pop_front();
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {
                        self.stdin.take();
                    }
                    Err(e) if transient(&e) => (),
                    Err(e) => return Err(e.into()),
                }
            }
            // Exit need not mean EOF (an inherited fd), or vice versa. Give final
            // replies and diagnostics a short window, not the next call's budget.
            if self.status.is_some()
                || (!self.closing && (self.stdout.is_none() || self.stdin.is_none()))
            {
                let until = drain.get_or_insert_with(|| Instant::now() + DRAIN);
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return match self.status {
                        Some(status) => self.exited(status),
                        None => Err(self.lost("closed its pipe", false)),
                    };
                }
                wait = wait.min(left).min(Duration::from_millis(10));
            }
            if self.closing {
                wait = wait.min(Duration::from_millis(10));
            }
            let fds = [self.wake.as_raw_fd(), fd(&self.stdout), fd(&self.stderr)];
            let write = (!writes.is_empty() && self.status.is_none()).then(|| fd(&self.stdin));
            unix::poll(&fds, write, wait)?;
        }
    }

    fn exited(&self, status: ExitStatus) -> Result<(), ClientError> {
        if self.closing && status.success() {
            Ok(())
        } else {
            Err(self.lost(format!("exited ({status})"), false))
        }
    }

    fn stderr(&mut self) -> io::Result<()> {
        let mut bytes = [0; 16384];
        if let Some(stderr) = &mut self.stderr {
            match read(stderr, &mut bytes)? {
                Some(0) => {
                    self.stderr.take();
                }
                Some(n) => {
                    self.tail.extend_from_slice(&bytes[..n]);
                    self.tail.drain(..self.tail.len().saturating_sub(4 * TAIL));
                }
                None => (),
            }
        }
        Ok(())
    }

    // One missed deadline loses every open call, not just the reply being
    // decoded. A caller may already have published that loss via its guard.
    fn remaining(
        &self,
        end: &End,
        clock: impl FnOnce() -> Instant,
    ) -> Result<Duration, ClientError> {
        let first = self.pending.values().min_by_key(|p| p.deadline);
        let now = clock();
        if let Some(reason) = end.get() {
            return Err(reason.clone());
        }
        let Some(first) = first else {
            return Ok(DRAIN);
        };
        let left = first.deadline.saturating_duration_since(now);
        if left.is_zero() {
            return Err(self.lost(
                format!("{} #{} timed out", first.method.as_str(), first.id),
                true,
            ));
        }
        Ok(DRAIN.min(left))
    }

    fn stdout(&mut self, end: &End) -> Result<(), ClientError> {
        let mut bytes = [0; 16384];
        let Some(stdout) = &mut self.stdout else {
            return Ok(());
        };
        if let Some(n) = read(stdout, &mut bytes)? {
            if n == 0 {
                self.stdout.take();
            }
            // A malformed line loses the host, never earlier replies that
            // happened to share the same read. Leave reassembly to LineReader.
            for part in bytes[..n].split_inclusive(|b| *b == b'\n') {
                for message in self.lines.push(part)? {
                    // The last LF can decode an entire accumulated frame.
                    // Decide again before settling it, never after sending it.
                    self.remaining(end, || {
                        #[cfg(test)]
                        if let Some(clock) = &self.decoded_at {
                            return clock();
                        }
                        Instant::now()
                    })?;
                    self.receive(message)?;
                }
            }
        }
        Ok(())
    }

    fn receive(&mut self, message: Message) -> Result<(), ClientError> {
        match message {
            Message::Event(event) => {
                // Never block the pump (including cancellation and deadlines)
                // behind a slow consumer. Disconnection means Client dropped.
                if let Err(TrySendError::Full(_)) = self.events.try_send(event) {
                    return Err(self.lost("runner event queue full", false));
                }
            }
            Message::Reply { id, result } => {
                let Some(p) = self.pending.get(&id) else {
                    return Ok(());
                };
                if let Err(e) = &result
                    && e.ends
                {
                    return Err(self.lost(e.message.clone(), false));
                }
                if p.method == Method::Close && result.is_ok() {
                    self.closing = true;
                    self.stdin.take();
                }
                let p = self.pending.remove(&id).unwrap();
                self.settle(p, result.map_err(ClientError::Rejected));
            }
            _ => return Err(self.lost("unexpected daemon frame", false)),
        }
        Ok(())
    }

    /// A look at every process takes a few milliseconds, and a process that
    /// does not mind TERM a second. Neither may hold up the other calls.
    fn settle(&mut self, mut call: Pending, reply: Reply) {
        call.answered.store(true, Ordering::Release);
        // Another run of a host with one mark for all of them still needs it.
        let alone = |mark: &Mark| !self.pending.values().any(|p| p.mark.as_ref() == Some(mark));
        let Some(mark) = call.mark.take().filter(alone) else {
            return call.reply(reply, &self.ring);
        };
        self.sweeps.retain(|s| !s.is_finished());
        let (hurry, ring) = (self.hurry.clone(), self.ring.clone());
        let sweep = thread::Builder::new()
            .name("test leftovers".into())
            .spawn(move || {
                mark.end(&hurry);
                call.reply(reply, &ring);
            });
        match sweep {
            Ok(sweep) => self.sweeps.push(sweep),
            // Its caller hears of a closed call: a run that is not answered.
            Err(e) => eprintln!("runner host: cannot end what a run left: {e}"),
        }
    }

    /// Kills the host, then ends what its runs left, `cut` the open ones, and
    /// only then looks whether something still runs: a test's own server can
    /// be in a group that the kill does not reach. The owner waits for this
    /// before it starts another host, so no test of that one meets a leftover.
    fn finish(&mut self, cut: &[Mark]) -> Result<(), String> {
        let killed = self.kill();
        self.hurry.store(true, Ordering::Release);
        Mark::end_all(cut, &self.hurry);
        self.sweeps.drain(..).for_each(|s| drop(s.join()));
        let Some((group, tree)) = killed? else {
            return Ok(());
        };
        until_none(Instant::now() + EXIT, || unix::left_of_group(group))
            // In its own group: the kill did not reach it.
            .and_then(|()| until_none(Instant::now() + DRAIN, || unix::left_of(&tree)))
            .map_err(|left| format!("runner host {group} stopped leaving {left}"))
    }

    /// The group that was killed and every process that was below it. None if
    /// the host is gone by its own close.
    fn kill(&mut self) -> Result<Option<(i32, Vec<i32>)>, String> {
        let Some(mut child) = self.child.take() else {
            return Ok(None);
        };
        // A successful Close is the runner's own teardown. An ordinary
        // child it leaves behind is diagnostic, not a failed forced stop.
        if self.closing && self.status.is_some_and(|s| s.success()) {
            return Ok(None);
        }
        let group = child.id() as i32;
        let mut tree = Some(Vec::new());
        if self.status.is_none() {
            tree = unix::descendants(group, DRAIN);
            unix::kill_group(&child);
            let _ = child.kill();
            // The kernel first frees its memory: more than 0.2 s for a Vitest
            // host of 1.5 GB, and seconds beside load. The reaper collects it.
            if let Err(error) = reap(child, DRAIN) {
                return Err(format!("runner host {group}: no reaper: {error}"));
            }
        }
        let Some(tree) = tree else {
            return Err(format!("runner host {group}: cannot read its processes"));
        };
        Ok(Some((group, tree)))
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = self.finish(&[]);
    }
}

fn until_none(end: Instant, left: impl Fn() -> Option<String>) -> Result<(), String> {
    while let Some(left) = left() {
        if Instant::now() >= end {
            return Err(left);
        }
        thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

// A child in kernel I/O can outlive even SIGKILL. Only hand off the child,
// never its pipes or the engine's channels.
fn reap(
    mut child: Child,
    budget: Duration,
) -> io::Result<Option<JoinHandle<io::Result<ExitStatus>>>> {
    let bound = Instant::now() + budget;
    while Instant::now() < bound {
        match child.try_wait() {
            Ok(Some(_)) => return Ok(None),
            Ok(None) => thread::sleep(Duration::from_millis(5)),
            Err(_) => break,
        }
    }
    thread::Builder::new()
        .name("runner-reaper".into())
        .spawn(move || child.wait())
        .map(Some)
}

fn fd(pipe: &Option<impl AsRawFd>) -> i32 {
    pipe.as_ref().map_or(-1, AsRawFd::as_raw_fd)
}
fn transient(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
    )
}
fn read(pipe: &mut impl Read, bytes: &mut [u8]) -> io::Result<Option<usize>> {
    match pipe.read(bytes) {
        Err(e) if transient(&e) => Ok(None),
        other => other.map(Some),
    }
}

#[test]
fn a_late_exit_is_reaped_without_waiting_for_it_here() {
    use std::process::Stdio;
    let mut child = Command::new("/bin/sh")
        .args(["-c", "read release; exit 42"])
        .env_clear()
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut release = child.stdin.take().unwrap();
    let waiter = reap(child, Duration::ZERO).unwrap().expect("still running");
    release.write_all(b"exit\n").unwrap();
    assert_eq!(waiter.join().unwrap().unwrap().code(), Some(42));
}
