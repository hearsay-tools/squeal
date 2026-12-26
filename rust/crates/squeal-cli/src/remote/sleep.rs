//! D12.4. Only absence or an explicit non-owner lets the CLI call a provider.
use crate::Io;
use squeal_daemon::{
    launch,
    scratch::Scratch,
    socket::{self, Request},
};
use squeal_json::{Value, object, parse, to_string};
use squeal_remote::{
    lease::is_slot,
    provider::{MachineRecord, MachineStatus},
    providers::provider_arc,
    prune::reattach,
    registry::{Machines, Patch, Registry},
};
use squeal_store::{
    ReadOptions, StoreKind,
    layout::{StorePaths, normalize, resolve_common_dir, worktree_id_of_real_path},
    read_with,
    repos::{worktree, worktree_liveness},
};
use squeal_worktree::WorktreeEnv;
use std::{
    io::{self, Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const ALWAYS_ON: &str = "always on; nothing to sleep";
const SLEPT: &str = "asked to sleep";
pub(crate) const TIMEOUT: Duration = Duration::from_secs(2);

type Answer = Result<Option<Value>, String>;

fn recorded(root: &str, id: &str, now: f64) -> Option<PathBuf> {
    let common = resolve_common_dir(Path::new(root)).ok()??;
    let options = ReadOptions {
        busy_timeout: Duration::from_secs(1),
        ..ReadOptions::ONCE
    };
    let row = read_with(
        &StorePaths::of(&common).store,
        StoreKind::Main,
        options,
        |s| worktree(s, id),
    )
    .ok()??;
    if !worktree_liveness(Some(&row), now).is_alive() {
        return None;
    }
    Some(row.daemon?.socket_path.into())
}
fn socket(env: &WorktreeEnv, id: &str) -> PathBuf {
    let name = format!("squeal-{id}.sock");
    env.vars()
        .get(std::ffi::OsStr::new("XDG_RUNTIME_DIR"))
        .map(Path::new)
        .filter(|dir| dir.is_absolute())
        .map(|dir| normalize(&dir.join(&name)))
        .filter(|path| path.as_os_str().len() <= 103)
        .unwrap_or_else(|| {
            PathBuf::from(format!(
                "/tmp/squeal-{}/{name}",
                squeal_presence::host::uid()
            ))
        })
}

struct Exchange<'a> {
    path: &'a Path,
    operation: &'a str,
    deadline: Instant,
}

impl Exchange<'_> {
    fn context(&self, phase: &str) -> String {
        let ms = self
            .deadline
            .saturating_duration_since(Instant::now())
            .as_millis();
        format!("({} {phase}, {ms} ms remaining)", self.operation)
    }

    fn error(&self, phase: &str, e: io::Error) -> String {
        format!(
            "Error: {}: {e} {}",
            self.path.display(),
            self.context(phase)
        )
    }

    fn timeout(&self, phase: &str) -> String {
        format!(
            "Error: no answer from {} in {} ms {}",
            self.path.display(),
            TIMEOUT.as_millis(),
            self.context(phase)
        )
    }

    fn remaining(&self, phase: &str) -> Result<Duration, String> {
        self.deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or_else(|| self.timeout(phase))
    }

    fn transfer(
        &self,
        stream: &mut UnixStream,
        events: i16,
        mut attempt: impl FnMut(&mut UnixStream) -> io::Result<usize>,
    ) -> Result<usize, String> {
        let (phase, wait) = if events == libc::POLLIN {
            ("read", "poll_read")
        } else {
            ("write", "poll_write")
        };
        loop {
            self.remaining(phase)?;
            match attempt(stream) {
                Ok(n) => return Ok(n),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
                Err(e) => return Err(self.error(phase, e)),
            }
            // Even POLLHUP can have a complete reply queued. Let read drain it.
            match poll(stream, events, self.remaining(wait)?) {
                Ok(true) => (),
                Ok(false) => return Err(self.timeout(wait)),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => (),
                Err(e) => return Err(self.error(wait, e)),
            }
        }
    }
}

#[allow(unsafe_code)]
fn poll(stream: &UnixStream, events: i16, remaining: Duration) -> io::Result<bool> {
    let mut fd = libc::pollfd {
        fd: stream.as_raw_fd(),
        events,
        revents: 0,
    };
    let ms = remaining.as_nanos().div_ceil(1_000_000) as i32; // At most TIMEOUT.
    // SAFETY: fd is one writable pollfd and the borrowed stream stays open for the call.
    let n = unsafe { libc::poll(&mut fd, 1, ms) };
    if n < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(n != 0)
    }
}

// A full Unix accept queue can block even connect(). Only the calling
// thread may send a request: a late connection is dropped unwritten.
pub(crate) fn ask(path: &Path, request: &Value) -> Answer {
    ask_checked(path, request, 1024 * 1024, Instant::now() + TIMEOUT, || {
        Ok(())
    })
}

/// The legacy lifecycle caller must revalidate its socket inode after
/// connect and before sending even the first byte of a mutation. `deadline` is
/// at most `TIMEOUT` away.
pub(crate) fn ask_checked(
    path: &Path,
    request: &Value,
    limit: usize,
    deadline: Instant,
    check: impl FnOnce() -> io::Result<()>,
) -> Answer {
    let exchange = Exchange {
        path,
        operation: request["type"].as_str().unwrap_or("remote-sleep"),
        deadline,
    };
    let (tx, rx) = mpsc::sync_channel(1);
    let target = path.to_owned();
    thread::Builder::new()
        .spawn(move || {
            let _ = tx.send(UnixStream::connect(target));
        })
        .map_err(|e| exchange.error("spawn_connect", e))?;
    let connected = rx
        .recv_timeout(exchange.remaining("connect")?)
        .map_err(|_| exchange.timeout("connect"))?;
    exchange.remaining("connect")?;
    let mut stream = match connected {
        Ok(s) => s,
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            return Ok(None);
        }
        Err(e) => return Err(exchange.error("connect", e)),
    };
    check().map_err(|e| exchange.error("verify_socket", e))?;
    // On Darwin, setting a socket timeout after peer close can fail with EINVAL
    // before we read the already buffered reply. Wait for readiness instead.
    stream
        .set_nonblocking(true)
        .map_err(|e| exchange.error("set_nonblocking", e))?;
    let line = format!("{}\n", to_string(request));
    let mut pending = line.as_bytes();
    while !pending.is_empty() {
        let n = exchange.transfer(&mut stream, libc::POLLOUT, |s| s.write(pending))?;
        if n == 0 {
            return Err(exchange.error("write", io::ErrorKind::WriteZero.into()));
        }
        pending = &pending[n..];
    }
    let mut bytes = Vec::new();
    let mut buf = [0; 4096];
    while bytes.len() < limit {
        let n = exchange.transfer(&mut stream, libc::POLLIN, |s| {
            s.read(&mut buf[..(limit - bytes.len()).min(4096)])
        })?;
        if n == 0 {
            return Err(format!(
                "Error: {} closed without an answer {}",
                path.display(),
                exchange.context("read")
            ));
        }
        if let Some(end) = buf[..n].iter().position(|&b| b == b'\n') {
            bytes.extend_from_slice(&buf[..end]);
            if let Ok(line) = std::str::from_utf8(&bytes)
                && let Ok(value) = parse(line)
            {
                return Ok(Some(value));
            }
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
    }
    Err(format!("Error: malformed answer from {}", path.display()))
}

// A connected clone owns the whole exchange. A missing root in a validated
// inventory permits the legacy probe, but a lost poll never does.
fn live(root: &str, id: &str) -> Answer {
    let by = Instant::now() + TIMEOUT;
    let (layout, owner) = match Scratch::open_live(Path::new(root))
        .and_then(|layout| socket::ping(&layout, by).map(|p| (layout, p)))
    {
        Ok(pair) => pair,
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            return Ok(None);
        }
        Err(e) => return Err(format!("Error: daemon of {root}: {e}")),
    };
    let call = |request, end| {
        socket::call(&layout, &owner, &request, end)
            .map_err(|e|format!("Error: daemon of {root}: {e}"))?
            .map_err(|e|format!(
                "the daemon of {root} cannot close its remote channel ({e:?}); run `squeal stop` there first"
            ))
    };
    let stats = call(Request::Stats, by)?;
    let Some(registration) = launch::registration(&stats, &owner.incarnation, id)
        .map_err(|e| format!("Error: daemon of {root}: {e}"))?
    else {
        return Ok(None);
    };
    let remote = |payload| {
        call(
            Request::Remote {
                root: root.into(),
                registration: registration.clone(),
                payload,
            },
            Instant::now() + TIMEOUT,
        )
        .map(Some)
    };
    let start = Instant::now();
    let answer = remote(object!("type"=>"remote-sleep"))?;
    settle(
        root,
        &layout.socket().map_err(|e| e.to_string())?,
        start,
        answer,
        remote,
    )
}

fn daemon(root: &str, env: &WorktreeEnv, now: f64) -> Answer {
    // worktreeIdFor hashes realpathSync(root). A removed worktree fails
    // lookup: don't send a sleep to a guessed address or provider.
    let real = Path::new(root)
        .canonicalize()
        .map_err(|e| format!("Error: realpath '{root}': {e}"))?;
    let root = real
        .to_str()
        .ok_or_else(|| format!("Error: invalid real path for {root}"))?;
    let id = worktree_id_of_real_path(root);
    if let Some(outcome) = live(root, &id)? {
        return Ok(Some(outcome));
    }
    let start = Instant::now();
    let fallback = socket(env, &id);
    let mut path = recorded(root, &id, now).unwrap_or_else(|| fallback.clone());
    let request = object!("type"=>"remote-sleep");
    let mut answer = ask(&path, &request)?;
    if answer.is_none() && path != fallback {
        path = fallback;
        answer = ask(&path, &request)?;
    }
    settle(root, &path, start, answer, |payload| ask(&path, &payload))
}

fn settle(
    root: &str,
    path: &Path,
    start: Instant,
    answer: Option<Value>,
    poll_status: impl Fn(Value) -> Answer,
) -> Answer {
    let Some(mut answer) = answer else {
        return Ok(None);
    };
    if answer["ok"].as_bool() != Some(true) {
        let error = answer["error"].as_str().unwrap_or("undefined");
        return Err(format!(
            "the daemon of {root} cannot close its remote channel ({error}); run `squeal stop` there first"
        ));
    }
    while answer["ok"].as_bool() == Some(true) && answer["type"] == "remote-sleep" {
        if answer["settled"].as_bool() == Some(true) {
            let outcome = &answer["outcome"];
            if outcome.as_object().is_some() {
                // A missing owner is not evidence of a different provider.
                let owned = matches!(
                    outcome["kind"].as_str(),
                    Some("busy" | "slept" | "always-on")
                ) && outcome["provider"].as_str().is_some_and(|s| !s.is_empty());
                if outcome["kind"] != "none" && !owned {
                    return Err(format!("Error: malformed answer from {}", path.display()));
                }
                return Ok(Some(outcome.clone()));
            }
            return Err(answer["error"]
                .as_str()
                .unwrap_or("the daemon's sleep failed")
                .into());
        }
        if start.elapsed() > Duration::from_secs(180) {
            break;
        }
        thread::sleep(Duration::from_millis(100));
        let poll = object!("type"=>"remote-sleep-status","requestId"=>answer["requestId"].clone());
        answer = poll_status(poll)?
            .ok_or_else(|| format!("the daemon of {root} ended during the sleep"))?;
    }
    Err(format!("the daemon of {root} did not finish the sleep"))
}

fn sleep(
    m: &MachineRecord,
    answer: &Answer,
    env: &WorktreeEnv,
    db: Registry<'_>,
) -> Result<&'static str, String> {
    if let Some(outcome) = answer.as_ref().map_err(Clone::clone)?
        && outcome["kind"] != "none"
        && outcome["provider"].as_js_str() == Some(&m.provider)
    {
        return match outcome["kind"].as_str() {
            Some("busy") => Err(outcome["reason"].as_str().unwrap_or("busy").into()),
            Some("slept") => Ok(SLEPT),
            _ => Ok(ALWAYS_ON),
        };
    }
    if !m.capabilities.sleep_on_idle {
        return Ok(ALWAYS_ON);
    }
    let mut machine = reattach(m, env, provider_arc).map_err(|e| e.to_string())?;
    machine.sleep().map_err(|e| e.to_string())?;
    db.update(
        m,
        Patch {
            status: Some(MachineStatus::Sleeping),
            ..Default::default()
        },
    )
    .map_err(|e| e.to_string())?;
    Ok(SLEPT)
}

pub(super) fn run(io: &mut Io<'_>, env: &WorktreeEnv, read: Machines, arg: &str) -> u8 {
    let asked = normalize(&io.cwd.join(arg));
    let path = asked.canonicalize().unwrap_or(asked);
    let root = read
        .machines
        .iter()
        .filter(|m| !is_slot(m))
        .filter_map(|m| m.worktree_root.as_str())
        .filter(|root| {
            let path = path.to_string_lossy();
            path == **root
                || path
                    .strip_prefix(*root)
                    .is_some_and(|tail| tail.starts_with('/'))
        })
        .max_by_key(|r| r.len());
    let Some(root) = root else {
        let _ = writeln!(
            io.stderr,
            "squeal pools sleep: no remote machine is tracked for {}",
            path.display()
        );
        return 1;
    };
    let answer = daemon(root, env, io.now);
    let mut code = 0;
    for m in read
        .machines
        .iter()
        .filter(|m| !is_slot(m) && m.worktree_root == root)
    {
        match sleep(m, &answer, env, Registry::new(&read.path)) {
            Ok(done) => {
                let _ = writeln!(io.stdout, "{}: {done}", m.id);
            }
            Err(why) => {
                let _ = writeln!(io.stderr, "{}: not slept: {why}", m.id);
                code = 1;
            }
        }
    }
    code
}
