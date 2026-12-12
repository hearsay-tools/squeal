//! [`collect`]: one command, its streams read on their own threads, the deadline and the output
//! limit kept by the caller's thread, which never waits on a pipe.

use std::io::{self, Read};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use crate::utf8::DecodedLen;
use crate::{Call, Collected, Ended, Env, Node, Policy};

/// How often the child's exit is looked at while no output arrives.
const POLL: Duration = Duration::from_millis(5);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stream {
    Out,
    Err,
}

/// A chunk of a stream; `None` when it closed or failed.
type Chunk = (Stream, Option<Vec<u8>>);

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

/// Reads `pipe` to its end on its own thread, a chunk at a time. Once the receiver is gone the
/// thread stops at its next chunk and drops the pipe, so a grandchild still writing gets
/// `EPIPE`; one that never writes keeps the thread waiting, not the caller.
fn read_on_thread(mut pipe: impl Read + Send + 'static, stream: Stream, tx: mpsc::Sender<Chunk>) {
    thread::spawn(move || {
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            match pipe.read(&mut buf) {
                Ok(0) | Err(_) => {
                    let _ = tx.send((stream, None));
                    return;
                }
                Ok(n) => {
                    if tx.send((stream, Some(buf[..n].to_vec()))).is_err() {
                        return;
                    }
                }
            }
        }
    });
}

/// The limit as `node` counts it.
struct Counter {
    node: Node,
    max: u64,
    out: DecodedLen,
    err: DecodedLen,
}

impl Counter {
    fn over(&mut self, stdout: &[u8], stderr: &[u8]) -> bool {
        match self.node {
            Node::ExecFile => {
                self.out.update(stdout) > self.max || self.err.update(stderr) > self.max
            }
            Node::ExecFileSync | Node::SpawnSyncStatus => {
                (stdout.len() + stderr.len()) as u64 > self.max
            }
        }
    }
}

/// `SIGTERM` to the child, then its exit is reaped on a thread of its own: like Node's
/// `execFile`, the caller does not wait for a child that ignores the signal.
#[allow(unsafe_code)] // One `kill(2)` with a pid this process spawned and has not reaped.
fn terminate(mut child: Child) {
    let pid = libc::pid_t::try_from(child.id()).unwrap_or(0);
    if pid > 0 {
        // SAFETY: `kill` takes plain integers; the pid is our unreaped child, so not reused.
        unsafe {
            libc::kill(pid, libc::SIGTERM);
        }
    }
    thread::spawn(move || {
        let _ = child.wait();
    });
}

fn ended_of(status: ExitStatus) -> Ended {
    status.code().map_or(Ended::Signalled, Ended::Exited)
}

/// Runs `call` under `policy`: `Err` when it cannot be started (Node's spawn error, which every
/// caller reads as no answer).
pub fn collect(call: &Call<'_>, policy: &Policy) -> io::Result<Collected> {
    let deadline = Instant::now() + policy.timeout;
    let mut child = command(call, policy).spawn()?;
    let (tx, rx) = mpsc::channel();
    let mut open = 0;
    if let Some(out) = child.stdout.take() {
        read_on_thread(out, Stream::Out, tx.clone());
        open += 1;
    }
    if let Some(err) = child.stderr.take() {
        read_on_thread(err, Stream::Err, tx.clone());
        open += 1;
    }
    drop(tx);
    let mut counter = Counter {
        node: policy.node,
        max: policy.max_buffer,
        out: DecodedLen::default(),
        err: DecodedLen::default(),
    };
    let mut got = Collected {
        stdout: Vec::new(),
        stderr: Vec::new(),
        ended: Ended::Killed,
        timed_out: false,
        overflowed: false,
    };
    let exited = run(&mut child, &rx, open, deadline, &mut counter, &mut got);
    drop(rx);
    match exited {
        Some(status) => got.ended = ended_of(status),
        None => terminate(child),
    }
    Ok(got)
}

/// Reads until every stream closed and the child exited, the deadline passed, or the output
/// went past the limit; the child's exit when it exited by then.
fn run(
    child: &mut Child,
    rx: &Receiver<Chunk>,
    mut open: usize,
    deadline: Instant,
    counter: &mut Counter,
    got: &mut Collected,
) -> Option<ExitStatus> {
    let mut exited: Option<ExitStatus> = None;
    loop {
        if exited.is_none() {
            exited = child.try_wait().ok().flatten();
        }
        if open == 0 && exited.is_some() {
            return exited;
        }
        let now = Instant::now();
        if now >= deadline {
            got.timed_out = true;
            // An exit by the deadline is the command's own, as Node's exit callback reports it.
            return exited.or_else(|| child.try_wait().ok().flatten());
        }
        let wait = if open == 0 {
            POLL
        } else {
            (deadline - now).min(POLL)
        };
        match rx.recv_timeout(wait) {
            Ok((stream, Some(bytes))) => {
                let into = if stream == Stream::Out {
                    &mut got.stdout
                } else {
                    &mut got.stderr
                };
                into.extend_from_slice(&bytes);
                if counter.over(&got.stdout, &got.stderr) {
                    got.overflowed = true;
                    // Past the limit every Node call fails; a child still running is killed.
                    return exited;
                }
            }
            Ok((_, None)) => open -= 1,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => open = 0,
        }
    }
}
