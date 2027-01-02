use crate::scratch::Scratch;
use rustix::fs::{OFlags, fcntl_setfl};
use squeal_worktree::WorktreeEnv;
use std::{
    io::{self, Read},
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

/// One call's fallback only. Run after ReadTree, outside SQL. Even an untracked
/// file defeats this proof. HEAD must be read *after* the clean status.
pub fn clean_head(scratch: &Scratch, env: &WorktreeEnv, deadline: Instant) -> Option<String> {
    let end = deadline.min(Instant::now() + Duration::from_secs(1));
    git(
        scratch,
        env,
        end,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--ignore-submodules=all",
        ],
        0,
    )?;
    let head = git(scratch, env, end, &["rev-parse", "--verify", "HEAD"], 65)?;
    let oid = head.strip_suffix(b"\n")?;
    crate::primitives::git_oid(oid).then(|| String::from_utf8(oid.to_vec()).unwrap())
}

fn git(
    scratch: &Scratch,
    env: &WorktreeEnv,
    end: Instant,
    args: &[&str],
    limit: usize,
) -> Option<Vec<u8>> {
    let (code, bytes) = bounded_git(scratch, env, end, args, limit)?;
    (code == 0).then_some(bytes)
}

// Do not wait on inherited descriptors. Any extra byte invalidates the proof.
// Establish the reaper before spawning the child. The caller checks the exit
// code: only the stop print needs to distinguish an unborn HEAD from failure.
pub(crate) fn bounded_git(
    scratch: &Scratch,
    env: &WorktreeEnv,
    end: Instant,
    args: &[&str],
    limit: usize,
) -> Option<(i32, Vec<u8>)> {
    struct Said(Instant, String);
    impl Drop for Said {
        fn drop(&mut self) {
            squeal_wire::probe::since(self.0, format_args!("own-git {}", self.1));
        }
    }
    let _said = Said(Instant::now(), args.iter().take(3).copied().collect::<Vec<_>>().join("_"));
    let mut command = git_command(scratch, env)?;
    command.args(args);
    if Instant::now() >= end {
        return None;
    }
    let (send, receive) = mpsc::sync_channel(1);
    thread::Builder::new()
        .name("stop-git".into())
        .spawn(move || {
            let _ = send.send(output(command, end, limit, || false));
        })
        .ok()?;
    let bytes = receive
        .recv_timeout(end.saturating_duration_since(Instant::now()))
        .ok()??;
    (Instant::now() < end).then_some(bytes)
}

pub(crate) fn git_command(scratch: &Scratch, env: &WorktreeEnv) -> Option<Command> {
    scratch.validate_root(env.root()).ok()?;
    let mut command = env.command(Path::new("/bin/sh")).ok()?;
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_NAMESPACE",
    ] {
        command.env_remove(key);
    }
    command
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args(["-c", "umask 077; exec \"$@\"", "stop-git"])
        .arg(env.git())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0);
    Some(command)
}
pub(crate) fn output(
    mut command: Command,
    end: Instant,
    limit: usize,
    stopped: impl Fn() -> bool,
) -> Option<(i32, Vec<u8>)> {
    if stopped() || Instant::now() >= end {
        return None;
    }
    let mut child = command.spawn().ok()?;
    let mut pipe = child.stdout.take().unwrap();
    let mut buf = vec![0; (limit + 1).min(65536)];
    let mut len = 0;
    if fcntl_setfl(&pipe, OFlags::NONBLOCK).is_ok() {
        while !stopped() && Instant::now() < end {
            if len == buf.len() {
                buf.resize((limit + 1).min(len * 2), 0);
            }
            match pipe.read(&mut buf[len..]) {
                Ok(0) => match child.try_wait() {
                    Ok(Some(status)) => {
                        buf.truncate(len);
                        return (Instant::now() < end).then_some((status.code()?, buf));
                    }
                    Ok(None) => (),
                    Err(_) => break,
                },
                Ok(n) => {
                    len += n;
                    if len > limit {
                        break;
                    }
                    continue;
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
                Err(_) => break,
            }
            thread::sleep(
                Duration::from_millis(2).min(end.saturating_duration_since(Instant::now())),
            );
        }
    }
    // Kill the entire private group; do not extend the hook deadline for reap.
    if let Some(pid) = rustix::process::Pid::from_raw(child.id() as i32) {
        let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}
