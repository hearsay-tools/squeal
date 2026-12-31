//! The daemon cannot use the CLI's unbounded signal-and-wait path (032 D14).
#![allow(unsafe_code)]

use super::WorktreeEnv;
use squeal_keys::js::js_trim;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(PartialEq, Eq)]
struct Stamp {
    dev: u64,
    inode: u64,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

fn executable(path: &Path) -> Option<Stamp> {
    if !path.is_absolute() {
        return None;
    }
    let m = path.metadata().ok()?;
    (m.is_file() && m.mode() & 0o111 != 0).then(|| Stamp {
        dev: m.dev(),
        inode: m.ino(),
        size: m.size(),
        modified: (m.mtime(), m.mtime_nsec()),
        changed: (m.ctime(), m.ctime_nsec()),
    })
}

/// One bounded cache per immutable registration, never shared across roots.
#[derive(Default)]
pub(super) struct Versions(
    Mutex<BTreeMap<PathBuf, (Stamp, String)>>,
    /// The session Node that last matched a pin.
    Mutex<Option<PathBuf>>,
);

impl Versions {
    pub fn version(&self, env: &WorktreeEnv, path: &Path, deadline: Instant) -> Option<String> {
        let before = executable(path)?;
        if let Some((stamp, version)) = self.0.lock().ok()?.get(path)
            && stamp == &before
        {
            return Some(version.clone());
        }
        let bytes = probe(env, path, &["--version"], deadline)?;
        let version = js_trim(std::str::from_utf8(&bytes).ok()?).to_owned();
        if before != executable(path)? {
            return None;
        }
        let mut entries = self.0.lock().ok()?;
        if entries.len() >= 16 {
            entries.clear();
        }
        entries.insert(path.to_owned(), (before, version.clone()));
        Some(version)
    }

    /// The session's Node when it is `expected`. A version manager's program
    /// picks a Node at each start, from files that change without it, so its
    /// own path cannot stand for the version: the Node it started does.
    pub fn session(
        &self,
        env: &WorktreeEnv,
        path: &Path,
        expected: &str,
        deadline: Instant,
    ) -> Option<PathBuf> {
        let is = |node: &Path| self.version(env, node, deadline).as_deref() == Some(expected);
        let known = self.1.lock().ok()?.clone();
        if let Some(known) = known.filter(|known| is(known)) {
            return Some(known);
        }
        if !is(path) {
            return None;
        }
        let mut node = shim(env, path, expected, deadline)?;
        if path.canonicalize().ok()? == node {
            node = path.to_owned();
        }
        *self.1.lock().ok()? = Some(node.clone());
        Some(node)
    }
}

/// A shim's target may change with the project's files even when its own
/// inode does not. Re-resolve on the next search and keep its argv[0].
pub(super) fn shim(
    env: &WorktreeEnv,
    path: &Path,
    expected: &str,
    deadline: Instant,
) -> Option<PathBuf> {
    const SELF: &str = r#"process.version + "\n" + process.execPath"#;
    let before = executable(path)?;
    let bytes = probe(env, path, &["-p", SELF], deadline)?;
    let mut lines = bytes.split(|&b| b == b'\n');
    if js_trim(std::str::from_utf8(lines.next()?).ok()?) != expected || before != executable(path)?
    {
        return None;
    }
    let line = lines.next()?;
    let binary = PathBuf::from(OsStr::from_bytes(line.trim_ascii()));
    executable(&binary)?;
    Some(binary)
}

fn probe(env: &WorktreeEnv, path: &Path, args: &[&str], deadline: Instant) -> Option<Vec<u8>> {
    let start = Instant::now();
    if start >= deadline {
        return None;
    }
    let mut child = env
        .command(path)
        .ok()?
        .args(args)
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    match collect(&mut child, deadline.min(start + Duration::from_secs(2))) {
        Ok(result) => result,
        Err(_) => {
            // SAFETY: this is our private group. collect never reaps the
            // leader on error, so the PID cannot have been reused.
            unsafe {
                libc::killpg(child.id() as libc::pid_t, libc::SIGKILL);
            }
            // Don't wait out an uninterruptible process on the caller's clock.
            std::thread::Builder::new()
                .spawn(move || child.wait())
                .ok()?;
            None
        }
    }
}

// Await both EOF and exit within the same budget. A grandchild can hold
// stdout open indefinitely, even after its parent has printed a valid reply.
fn collect(child: &mut Child, deadline: Instant) -> io::Result<Option<Vec<u8>>> {
    let mut pipe = child.stdout.take().unwrap();
    let mut fd = libc::pollfd {
        fd: pipe.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let mut output = Vec::new();
    let mut buf = [0; 4096];
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        if fd.fd == -1 {
            if let Some(status) = child.try_wait()? {
                return Ok(status.success().then_some(output));
            }
            std::thread::sleep(left.min(Duration::from_millis(1)));
            continue;
        }
        // SAFETY: poll borrows this one live descriptor for the call.
        // We are its only reader, so data or EOF is still ready on return.
        let n = unsafe { libc::poll(&mut fd, 1, left.as_millis().max(1) as i32) };
        if n < 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(error);
        }
        if n == 0 {
            break;
        }
        match pipe.read(&mut buf)? {
            0 => fd.fd = -1,
            n if output.len() + n <= 16 * 1024 => output.extend_from_slice(&buf[..n]),
            _ => return Err(io::Error::other("oversized Node probe response")),
        }
    }
    Err(io::ErrorKind::TimedOut.into())
}
