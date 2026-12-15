//! Git output is binary. Pump stdin alongside both output streams (check-attr
//! and cat-file can fill their output pipes while still reading requests).
use rustix::{
    fs::{OFlags, fcntl_getfl, fcntl_setfl},
    process::{Pid, Signal, kill_process_group},
};
use squeal_worktree::WorktreeEnv;
use std::{
    io::{self, Read, Write},
    os::{fd::AsFd, unix::process::CommandExt},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub(super) fn command(env: &WorktreeEnv) -> io::Result<Command> {
    let mut cmd = env.command(env.git())?;
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
    ] {
        cmd.env_remove(key);
    }
    cmd.env("GIT_OPTIONAL_LOCKS", "0");
    Ok(cmd)
}

pub(super) fn run(env: &WorktreeEnv, args: &[&str], input: &[u8]) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut cmd = command(env)?;
    let what = || format!("squeal: git {} in {}", args.join(" "), env.root().display());
    let (code, err) = pump(cmd.args(args), input, |chunk| {
        bytes.extend_from_slice(chunk);
        Ok(())
    })
    .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", what())))?;
    if code == Some(0) || (args.first() == Some(&"config") && code == Some(1)) {
        return Ok(bytes);
    }
    Err(io::Error::other(format!(
        "{} exited {}: {}",
        what(),
        code.map_or("null".into(), |c| c.to_string()),
        String::from_utf8_lossy(&err).trim()
    )))
}

struct Running(Option<Child>);
impl Drop for Running {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            // No wait on an inherited pipe, even if a filter ignores TERM.
            let pid = Pid::from_raw(child.id() as i32).unwrap();
            if kill_process_group(pid, Signal::KILL).is_err() {
                let _ = child.kill();
            }
            thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}
fn pipe<T: AsFd>(p: &mut Option<T>) -> io::Result<Option<T>> {
    let fd = p.as_ref().unwrap();
    fcntl_setfl(fd, fcntl_getfl(fd)? | OFlags::NONBLOCK)?;
    Ok(p.take())
}
fn drain(
    stream: &mut Option<impl Read>,
    mut receive: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<bool> {
    let Some(s) = stream else { return Ok(false) };
    let mut buf = [0; 65536];
    match s.read(&mut buf) {
        Ok(0) => *stream = None,
        Ok(n) => receive(&buf[..n])?,
        Err(e) if retry(&e) => return Ok(false),
        Err(e) => return Err(e),
    }
    Ok(true)
}
fn retry(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
    )
}

pub(super) fn pump(
    cmd: &mut Command,
    mut input: &[u8],
    mut receive: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<(Option<i32>, Vec<u8>)> {
    let mut running = Running(Some(
        cmd.process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?,
    ));
    let child = running.0.as_mut().unwrap();
    let mut stdin = pipe(&mut child.stdin)?;
    let mut stdout = pipe(&mut child.stdout)?;
    let mut stderr = pipe(&mut child.stderr)?;
    let mut err = vec![];
    let mut last = Instant::now();
    loop {
        let mut progress = false;
        if input.is_empty() {
            stdin.take();
        }
        if let Some(writer) = &mut stdin {
            match writer.write(input) {
                Ok(n) => {
                    input = &input[n..];
                    progress = n > 0;
                }
                Err(e) if retry(&e) => (),
                Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {
                    stdin.take();
                }
                Err(e) => return Err(e),
            }
        }
        progress |= drain(&mut stdout, &mut receive)?;
        progress |= drain(&mut stderr, |b| {
            err.extend_from_slice(b);
            Ok(())
        })?;
        if stdout.is_none()
            && stderr.is_none()
            && let Some(status) = child.try_wait()?
        {
            running.0.take();
            return Ok((status.code(), err));
        }
        if progress {
            last = Instant::now();
        } else if last.elapsed() >= Duration::from_secs(120) {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "git stopped responding",
            ));
        } else {
            thread::sleep(Duration::from_millis(1));
        }
    }
}
