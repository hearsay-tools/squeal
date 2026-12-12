//! [`collect`]: one command, its pipes read on the caller's thread with `poll(2)`, as Node's
//! event loop reads them. At the deadline or past the limit the pipes are closed and the child,
//! if still running, gets `SIGTERM`; then its exit is waited for, as Node waits for it.

use std::io::{self, Read};
use std::os::fd::{AsRawFd, RawFd};
use std::process::{Child, ChildStderr, ChildStdout, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use crate::utf8::DecodedLen;
use crate::{Call, Collected, Ended, Env, Node, Policy};

/// How often the child's exit is looked at once every pipe closed.
const POLL: Duration = Duration::from_millis(5);

fn command(call: &Call<'_>, policy: &Policy) -> Command {
    let mut command = Command::new(call.program);
    command.args(call.args);
    if let Some(cwd) = call.cwd {
        command.current_dir(cwd);
    }
    match call.env {
        Env::Inherit { set, remove } => {
            for (name, value) in set {
                command.env(name, value);
            }
            for name in remove {
                command.env_remove(name);
            }
        }
        Env::Exact(vars) => {
            command.env_clear();
            for (name, value) in vars {
                command.env(name, value);
            }
        }
    }
    let stderr = if policy.read_stderr {
        Stdio::piped()
    } else {
        Stdio::null()
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(stderr);
    command
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stream {
    Out,
    Err,
}

/// The limit as `node` counts it.
struct Counter {
    node: Node,
    max: u64,
    out: DecodedLen,
    err: DecodedLen,
}

impl Counter {
    /// Whether what was read is past the limit. `ended` names a stream that just closed, whose
    /// decoder `execFile` then flushes (an incomplete sequence is one U+FFFD).
    fn over(&mut self, stdout: &[u8], stderr: &[u8], ended: Option<Stream>) -> bool {
        match self.node {
            Node::ExecFile => {
                let out = if ended == Some(Stream::Out) {
                    self.out.finish(stdout)
                } else {
                    self.out.update(stdout)
                };
                let err = if ended == Some(Stream::Err) {
                    self.err.finish(stderr)
                } else {
                    self.err.update(stderr)
                };
                out > self.max || err > self.max
            }
            Node::ExecFileSync | Node::SpawnSyncStatus => {
                (stdout.len() + stderr.len()) as u64 > self.max
            }
        }
    }
}

/// The pipes still open; dropping one closes it.
struct Pipes {
    out: Option<ChildStdout>,
    err: Option<ChildStderr>,
}

impl Pipes {
    fn open(&self) -> bool {
        self.out.is_some() || self.err.is_some()
    }

    fn fds(&self) -> impl Iterator<Item = RawFd> {
        [
            self.out.as_ref().map(AsRawFd::as_raw_fd),
            self.err.as_ref().map(AsRawFd::as_raw_fd),
        ]
        .into_iter()
        .flatten()
    }
}

#[allow(unsafe_code)] // `fcntl` on a pipe this process owns.
fn set_nonblocking(fd: RawFd) -> io::Result<()> {
    // SAFETY: `fcntl` with `F_GETFL` and `F_SETFL` on an open descriptor touches no memory.
    let ok = unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        flags >= 0 && libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) >= 0
    };
    if ok {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Waits until a pipe is readable or closed, or `wait` passed.
#[allow(unsafe_code)] // `poll` over descriptors this process owns.
fn wait_readable(pipes: &Pipes, wait: Duration) {
    let mut fds: Vec<libc::pollfd> = pipes
        .fds()
        .map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        })
        .collect();
    let ms = libc::c_int::try_from(wait.as_millis().max(1)).unwrap_or(libc::c_int::MAX);
    // SAFETY: `fds` is a live array of `pollfd` of the length given. An interrupted or failed
    // poll only means the pipes are read again sooner.
    unsafe {
        libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, ms);
    }
}

/// What one read of a pipe gave.
enum Chunk {
    /// Bytes, appended to the stream's output.
    Data,
    /// Nothing until the child writes again.
    Empty,
    /// The pipe's end (or a read error, which Node reads as the end too).
    End,
}

/// One read of at most 64 KiB, as libuv reads a pipe, appended to `into`.
fn read_chunk(pipe: &mut impl Read, into: &mut Vec<u8>) -> Chunk {
    let mut buf = [0u8; 64 * 1024];
    loop {
        return match pipe.read(&mut buf) {
            Ok(0) => Chunk::End,
            Ok(n) => {
                into.extend_from_slice(&buf[..n]);
                Chunk::Data
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Chunk::Empty,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => Chunk::End,
        };
    }
}

/// Why reading stopped before the command ended on its own.
enum Stop {
    Deadline,
    Overflow,
}

/// Runs `call` under `policy`: `Err` when it cannot be started (Node's spawn error, which every
/// caller reads as no answer).
pub fn collect(call: &Call<'_>, policy: &Policy) -> io::Result<Collected> {
    let deadline = Instant::now() + policy.timeout;
    let mut child = command(call, policy).spawn()?;
    let mut pipes = Pipes {
        out: child.stdout.take(),
        err: child.stderr.take(),
    };
    let nonblocking = pipes.fds().try_for_each(set_nonblocking);
    if let Err(e) = nonblocking {
        let _ = terminate_and_wait(&mut child, pipes, policy.node);
        return Err(e);
    }
    let mut counter = Counter {
        node: policy.node,
        max: policy.max_buffer,
        out: DecodedLen::default(),
        err: DecodedLen::default(),
    };
    let mut got = Collected {
        stdout: Vec::new(),
        stderr: Vec::new(),
        ended: Ended::Signalled,
        timed_out: false,
        overflowed: false,
        terminated: false,
    };
    let status = match read(&mut child, &mut pipes, deadline, &mut counter, &mut got) {
        Ok(status) => status,
        Err(stop) => {
            match stop {
                Stop::Deadline => got.timed_out = true,
                Stop::Overflow => got.overflowed = true,
            }
            // A child that exited by now keeps that exit, unsignalled: Node sends `SIGTERM`
            // only to a running child. Else it is sent one, and its exit, however late, is
            // its end.
            if let Ok(Some(status)) = child.try_wait() {
                drop(pipes);
                status
            } else {
                got.terminated = true;
                terminate_and_wait(&mut child, pipes, policy.node)?
            }
        }
    };
    got.ended = status.code().map_or(Ended::Signalled, Ended::Exited);
    Ok(got)
}

/// Reads until every pipe closed and the child exited (`Ok`, its status), or until the deadline
/// passed or the output went past the limit (`Err`).
fn read(
    child: &mut Child,
    pipes: &mut Pipes,
    deadline: Instant,
    counter: &mut Counter,
    got: &mut Collected,
) -> Result<ExitStatus, Stop> {
    while pipes.open() {
        let now = Instant::now();
        if now >= deadline {
            return Err(Stop::Deadline);
        }
        wait_readable(pipes, deadline - now);
        // Each chunk is counted as it arrives, as Node counts each `data` event.
        for stream in [Stream::Out, Stream::Err] {
            loop {
                let chunk = match stream {
                    Stream::Out => pipes.out.as_mut().map(|p| read_chunk(p, &mut got.stdout)),
                    Stream::Err => pipes.err.as_mut().map(|p| read_chunk(p, &mut got.stderr)),
                };
                let ended = match chunk {
                    None | Some(Chunk::Empty) => break,
                    Some(Chunk::Data) => None,
                    Some(Chunk::End) => {
                        match stream {
                            Stream::Out => pipes.out = None,
                            Stream::Err => pipes.err = None,
                        }
                        Some(stream)
                    }
                };
                if counter.over(&got.stdout, &got.stderr, ended) {
                    return Err(Stop::Overflow);
                }
                if ended.is_some() {
                    break;
                }
            }
        }
    }
    // Every pipe closed: Node answers once the child exits, the deadline still running.
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Ok(status);
        }
        let now = Instant::now();
        if now >= deadline {
            return Err(Stop::Deadline);
        }
        std::thread::sleep((deadline - now).min(POLL));
    }
}

/// Sends `SIGTERM` and closes the pipes, so a later write by the child fails (`EPIPE`) and a
/// grandchild holding one cannot hold the caller, in `node`'s order: `execFile` destroys its
/// streams and then kills; `spawnSync` (and `execFileSync`) kills and then closes them. Then it
/// waits for the exit without bound, as Node waits: a child that ignores the signal holds the
/// caller in both (`NOTES.md`, "After `SIGTERM`").
fn terminate_and_wait(child: &mut Child, pipes: Pipes, node: Node) -> io::Result<ExitStatus> {
    if node == Node::ExecFile {
        drop(pipes);
        sigterm(child);
    } else {
        sigterm(child);
        drop(pipes);
    }
    child.wait()
}

#[allow(unsafe_code)] // One `kill(2)` with a pid this process spawned and has not reaped.
fn sigterm(child: &Child) {
    let pid = libc::pid_t::try_from(child.id()).unwrap_or(0);
    if pid > 0 {
        // SAFETY: `kill` takes plain integers; the pid is our unreaped child, so not reused.
        unsafe {
            libc::kill(pid, libc::SIGTERM);
        }
    }
}
