//! Duplex nonblocking pump shared by local hooks, git and streaming bootstrap
//! SSH. Never wait for inherited pipes outside the caller's deadline.
use crate::ssh::SshChild;
use rustix::{
    fs::{OFlags, fcntl_getfl, fcntl_setfl},
    process::{Pid, Signal, kill_process_group},
};
use std::{
    fs::File,
    io::{self, Read, Write},
    os::{fd::AsFd, unix::process::CommandExt},
    process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

struct Group(Option<Child>);
impl Drop for Group {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            // Never reap the leader before terminating the group: its PID
            // is then unavailable for reuse even if descendants own the pipes.
            if kill_process_group(Pid::from_raw(child.id() as i32).unwrap(), Signal::KILL).is_err()
            {
                let _ = child.kill();
            }
            thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}
struct Pipes {
    stdin: Option<ChildStdin>,
    stdout: Option<ChildStdout>,
    stderr: Option<ChildStderr>,
}
fn setup(p: &Option<impl AsFd>) -> io::Result<()> {
    if let Some(fd) = p {
        fcntl_setfl(fd, fcntl_getfl(fd)? | OFlags::NONBLOCK)?;
    }
    Ok(())
}
fn retry(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
    )
}
fn drain(pipe: &mut Option<impl Read>, buf: &mut Vec<u8>) -> io::Result<bool> {
    let Some(p) = pipe else { return Ok(false) };
    let mut bytes = [0; 65536];
    match p.read(&mut bytes) {
        Ok(0) => *pipe = None,
        Ok(n) => buf.extend_from_slice(&bytes[..n]),
        Err(e) if retry(&e) => return Ok(false),
        Err(e) => return Err(e),
    }
    Ok(true)
}
fn feed(pipe: &mut Option<ChildStdin>, input: &mut impl io::BufRead) -> io::Result<bool> {
    let Some(p) = pipe else { return Ok(false) };
    let buf = input.fill_buf()?;
    if buf.is_empty() {
        *pipe = None;
        return Ok(true);
    }
    match p.write(buf) {
        Ok(n) => input.consume(n),
        Err(e) if retry(&e) => return Ok(false),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => *pipe = None,
        Err(e) => return Err(e),
    }
    Ok(true)
}
pub(crate) struct Output {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: String,
}
impl Output {
    pub fn last(&self) -> &str {
        self.stderr.trim().lines().next_back().unwrap_or_default()
    }
}
fn tail(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let units: Vec<_> = text.encode_utf16().collect();
    String::from_utf16_lossy(&units[units.len().saturating_sub(4000)..])
}
fn interrupted(why: &str, kind: io::ErrorKind, stderr: &[u8]) -> io::Error {
    let text = tail(stderr);
    let message = match text.trim().lines().next_back() {
        Some(line) => format!("{why}: {line}"),
        None => why.to_owned(),
    };
    io::Error::new(kind, message)
}
fn pump(
    mut pipes: Pipes,
    mut wait: impl FnMut() -> io::Result<Option<ExitStatus>>,
    mut input: impl io::BufRead,
    ms: u64,
    cancel: Option<&AtomicBool>,
    limit: usize,
) -> io::Result<Output> {
    let start = Instant::now();
    let timeout = Duration::from_millis(ms);
    setup(&pipes.stdin)?;
    setup(&pipes.stdout)?;
    setup(&pipes.stderr)?;
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    loop {
        if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
            return Err(interrupted("was aborted", io::ErrorKind::Other, &stderr));
        }
        if start.elapsed() >= timeout {
            return Err(interrupted(
                &format!("did not finish within {ms} ms"),
                io::ErrorKind::TimedOut,
                &stderr,
            ));
        }
        let mut progress = feed(&mut pipes.stdin, &mut input)?;
        progress |= drain(&mut pipes.stdout, &mut stdout)?;
        progress |= drain(&mut pipes.stderr, &mut stderr)?;
        if stdout.len() > limit {
            return Err(io::Error::other("output exceeds maxBuffer"));
        }
        if stderr.len() > 32000 {
            stderr.drain(..stderr.len() - 16000);
        }
        if pipes.stdout.is_none()
            && pipes.stderr.is_none()
            && let Some(status) = wait()?
        {
            return Ok(Output {
                status,
                stdout,
                stderr: tail(&stderr),
            });
        }
        if !progress {
            thread::sleep(Duration::from_millis(2));
        }
    }
}
pub(crate) fn run(
    cmd: &mut Command,
    input: &[u8],
    ms: u64,
    cancel: Option<&AtomicBool>,
    limit: usize,
) -> io::Result<Output> {
    run_with(cmd, input, ms, cancel, limit, AfterSpawn::Cancellable)
}
/// As `run`, but `file` gets the output and memory holds none of it.
pub(crate) fn run_into(
    cmd: &mut Command,
    file: File,
    input: &[u8],
    ms: u64,
    cancel: Option<&AtomicBool>,
) -> io::Result<Output> {
    spawn(
        cmd.stdout(file),
        input,
        ms,
        cancel,
        0,
        AfterSpawn::Cancellable,
    )
}
pub(crate) enum AfterSpawn {
    Cancellable,
    DrainAnswer,
}
pub(crate) fn run_with(
    cmd: &mut Command,
    input: &[u8],
    ms: u64,
    cancel: Option<&AtomicBool>,
    limit: usize,
    after: AfterSpawn,
) -> io::Result<Output> {
    spawn(cmd.stdout(Stdio::piped()), input, ms, cancel, limit, after)
}
fn spawn(
    cmd: &mut Command,
    input: &[u8],
    ms: u64,
    cancel: Option<&AtomicBool>,
    limit: usize,
    after: AfterSpawn,
) -> io::Result<Output> {
    if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
        return Err(io::Error::other("was aborted"));
    }
    let mut child = cmd
        .process_group(0)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| io::Error::new(e.kind(), format!("could not start: {e}")))?;
    let pipes = Pipes {
        stdin: child.stdin.take(),
        stdout: child.stdout.take(),
        stderr: child.stderr.take(),
    };
    let mut group = Group(Some(child));
    let out = pump(
        pipes,
        || group.0.as_mut().unwrap().try_wait(),
        input,
        ms,
        match after {
            AfterSpawn::Cancellable => cancel,
            AfterSpawn::DrainAnswer => None,
        },
        limit,
    )?;
    group.0.take();
    Ok(out)
}
pub(crate) fn stream(
    mut child: SshChild,
    input: impl io::BufRead,
    ms: u64,
    cancel: Option<&AtomicBool>,
) -> io::Result<Output> {
    let pipes = Pipes {
        stdin: child.stdin.take(),
        stdout: child.stdout.take(),
        stderr: child.stderr.take(),
    };
    pump(
        pipes,
        || child.try_wait(),
        input,
        ms,
        cancel,
        64 * 1024 * 1024,
    )
}
