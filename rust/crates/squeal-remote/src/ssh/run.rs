//! Nonblocking duplex I/O. No reader/writer threads to join when an inherited
//! pipe outlives the ssh leader. Check the deadline even on continuous traffic.
use super::{SshChild, process::TICK, spawn_ssh};
use crate::provider::SshTarget;
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
use squeal_json::JsString;
use squeal_keys::js::{is_js_whitespace, js_trim};
use squeal_worktree::WorktreeEnv;
use std::{
    io::{self, Read, Write},
    os::fd::AsFd,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
pub struct RunOptions<'a> {
    pub deadline_ms: u64,
    pub input: &'a [u8],
    pub cancelled: Option<&'a AtomicBool>,
    /// Set once ssh let the command in, whatever its exit code.
    pub let_in: Option<&'a AtomicBool>,
}
impl RunOptions<'_> {
    pub fn new(deadline_ms: u64) -> Self {
        Self {
            deadline_ms,
            input: &[],
            cancelled: None,
            let_in: None,
        }
    }
    fn aborted(&self) -> bool {
        self.cancelled.is_some_and(|c| c.load(Ordering::Acquire))
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct SshResult {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: JsString,
    pub failure: Option<String>,
}

pub fn ssh_failure(what: &str, result: &SshResult) -> String {
    let stderr = result.stderr.to_string_lossy();
    let why = result
        .failure
        .as_deref()
        .or_else(|| stderr.lines().next_back());
    match why {
        Some(text) => format!("{what}: {text}"),
        None => format!(
            "{what}: exit code {}",
            result
                .code
                .map_or_else(|| "null".into(), |code| code.to_string())
        ),
    }
}

pub fn ssh_run(
    env: &WorktreeEnv,
    target: &SshTarget,
    remote: &str,
    options: RunOptions<'_>,
) -> SshResult {
    if options.aborted() {
        return SshResult {
            failure: Some("aborted before it started".into()),
            ..Default::default()
        };
    }
    let child = match spawn_ssh(env, target, remote) {
        Ok(child) => child,
        Err(e) => {
            let program = super::program(target).display();
            return SshResult {
                failure: Some(format!("could not start ssh: spawn {program} {e}")),
                ..Default::default()
            };
        }
    };
    let result = collect(child, options, false);
    // 255 is ssh's own failure.
    if let Some(let_in) = options.let_in
        && !matches!(result.code, None | Some(255))
    {
        let_in.store(true, Ordering::Release);
    }
    result
}

/// Local git and requires.commands use Node's synchronous 1 MiB output cap,
/// but never its unbounded wait for a child ignoring SIGTERM (032 D14).
pub(crate) fn local_probe(cmd: &mut Command, ignore_stderr: bool) -> Option<SshResult> {
    let err = if ignore_stderr {
        Stdio::null()
    } else {
        Stdio::piped()
    };
    let child =
        SshChild::spawn(cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(err)).ok()?;
    let result = collect(child, RunOptions::new(30_000), true);
    result.failure.is_none().then_some(result)
}

const KEEP: usize = 4000;

fn collect(mut child: SshChild, options: RunOptions<'_>, local: bool) -> SshResult {
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let end = pump(&mut child, options, &mut stdout, &mut stderr, local);
    let stderr = String::from_utf8_lossy(&stderr);
    let stderr = if local {
        JsString::from(js_trim(&stderr))
    } else {
        // ssh.ts slices before trimming. The first unit may be a lone low surrogate.
        let units: Vec<_> = stderr.encode_utf16().collect();
        trimmed(&units[units.len().saturating_sub(KEEP)..])
    };
    let (code, failure) = match end {
        Ok(code) => (code, None),
        Err(e) => (None, Some(e.to_string())),
    };
    SshResult {
        code,
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr,
        failure,
    }
}

pub(super) fn trimmed(units: &[u16]) -> JsString {
    let nonspace = |&unit: &u16| !char::from_u32(unit.into()).is_some_and(is_js_whitespace);
    let Some(start) = units.iter().position(nonspace) else {
        return JsString::new();
    };
    let end = units.iter().rposition(nonspace).unwrap();
    JsString::from_utf16(units[start..=end].to_vec())
}

fn nonblocking(pipe: &impl AsFd) -> io::Result<()> {
    Ok(fcntl_setfl(pipe, fcntl_getfl(pipe)? | OFlags::NONBLOCK)?)
}

fn pump(
    child: &mut SshChild,
    mut options: RunOptions<'_>,
    stdout: &mut Vec<u8>,
    stderr: &mut Vec<u8>,
    local: bool,
) -> io::Result<Option<i32>> {
    let start = Instant::now();
    let timeout = Duration::from_millis(options.deadline_ms);
    if let Some(pipe) = &child.stdin {
        nonblocking(pipe)?;
    }
    nonblocking(child.stdout.as_ref().unwrap())?;
    if let Some(pipe) = &child.stderr {
        nonblocking(pipe)?;
    }
    loop {
        if options.aborted() {
            return Err(io::Error::other("aborted"));
        }
        if start.elapsed() >= timeout {
            return Err(io::Error::other(format!(
                "no answer within {} ms",
                options.deadline_ms
            )));
        }
        let mut progress = feed(child, &mut options.input)?;
        progress |= drain(&mut child.stdout, stdout)?;
        progress |= drain(&mut child.stderr, stderr)?;
        if local && stdout.len() + stderr.len() > squeal_exec::NODE_MAX_BUFFER as usize {
            return Err(io::Error::other("output exceeds maxBuffer"));
        }
        // Four bytes per UTF-16 unit is an upper bound even at a split code point.
        if !local && stderr.len() > KEEP * 8 {
            stderr.drain(..stderr.len() - KEEP * 4);
        }
        if child.stdout.is_none()
            && child.stderr.is_none()
            && let Some(status) = child.try_wait()?
        {
            return Ok(status.code());
        }
        if !progress {
            thread::sleep(TICK.min(timeout.saturating_sub(start.elapsed())));
        }
    }
}

fn feed(child: &mut SshChild, input: &mut &[u8]) -> io::Result<bool> {
    if input.is_empty() {
        child.stdin.take();
    }
    let Some(stdin) = &mut child.stdin else {
        return Ok(false);
    };
    match stdin.write(input) {
        Ok(n) => {
            *input = &input[n..];
            Ok(n != 0)
        }
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {
            child.stdin.take();
            Ok(true)
        }
        Err(e) if retry(&e) => Ok(false),
        Err(e) => Err(e),
    }
}

fn drain(pipe: &mut Option<impl Read>, bytes: &mut Vec<u8>) -> io::Result<bool> {
    let Some(stream) = pipe else { return Ok(false) };
    let mut buf = [0; 16 * 1024];
    match stream.read(&mut buf) {
        Ok(0) => {
            *pipe = None;
            Ok(true)
        }
        Ok(n) => {
            bytes.extend_from_slice(&buf[..n]);
            Ok(true)
        }
        Err(e) if retry(&e) => Ok(false),
        Err(e) => Err(e),
    }
}
fn retry(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
    )
}
