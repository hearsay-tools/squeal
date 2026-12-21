//! A test-side relay in front of a clone's socket (beta.5 R6, 032-348).
//! The CLI under test reaches the daemon through the relay by its own
//! `XDG_RUNTIME_DIR`, so no product switch is needed. A rule runs before
//! each request is forwarded: it can delay one kind of call or stage a
//! publication. Every call is logged with its timing and reply, which the
//! tests print when they fail (macOS CI has no other per-pass timing).
use super::Repo;
use std::{
    fs,
    io::{Read, Write},
    net::Shutdown,
    os::unix::{
        fs::{DirBuilderExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Request tags (`squeal_daemon::socket::message`).
pub(super) const STATUS: u8 = 2;
pub(super) const REFRESH: u8 = 4;
pub(super) const CHECKPOINT: u8 = 14;

/// One request as the relay saw it. `at` and `took` count from the relay's
/// start, which is just before the CLI is spawned.
#[derive(Clone, Debug)]
pub(super) struct Call {
    pub tag: u8,
    /// The request body (tag stripped).
    pub body: String,
    pub at: Duration,
    /// Rule delay plus round trip; `None` while the call is still open.
    pub took: Option<Duration>,
    /// The reply frame's JSON, or empty when the client left first.
    pub reply: String,
}

impl Call {
    /// A pass's own before or proof checkpoint (no files), not a reader query.
    pub fn plain_checkpoint(&self) -> bool {
        self.tag == CHECKPOINT && self.body.ends_with(",[]]]")
    }
}

/// Called before a request is forwarded, with its tag, body and the time
/// since the relay started. It may sleep.
pub(super) type Rule = dyn Fn(u8, &str, Duration) + Send + Sync;

pub(super) struct Relay {
    runtime: tempfile::TempDir,
    started: Instant,
    log: Arc<Mutex<Vec<Call>>>,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
}

impl Relay {
    pub fn new(r: &Repo, rule: impl Fn(u8, &str, Duration) + Send + Sync + 'static) -> Self {
        let real = real_socket(&r.home);
        let runtime = tempfile::tempdir_in("/tmp").unwrap();
        let dir = runtime.path().canonicalize().unwrap().join("squeal");
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let path = dir.join(real.file_name().unwrap());
        let listener = UnixListener::bind(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let started = Instant::now();
        let log = Arc::new(Mutex::new(vec![]));
        let stop = Arc::new(AtomicBool::new(false));
        let rule: Arc<Rule> = Arc::new(rule);
        let accept = {
            let (log, stop) = (log.clone(), stop.clone());
            thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((client, _)) => {
                            let (real, log, rule) = (real.clone(), log.clone(), rule.clone());
                            thread::spawn(move || relay(client, &real, started, &*rule, &log));
                        }
                        Err(_) => thread::sleep(Duration::from_millis(1)),
                    }
                }
            })
        };
        Self {
            runtime,
            started,
            log,
            stop,
            accept: Some(accept),
        }
    }

    pub fn runtime(&self) -> PathBuf {
        self.runtime.path().canonicalize().unwrap()
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    pub fn calls(&self) -> Vec<Call> {
        let mut calls = self.log.lock().unwrap().clone();
        calls.sort_by_key(|c| c.at);
        calls
    }

    /// One line a call: start, duration, kind, and a short reply.
    pub fn timeline(&self) -> String {
        let mut out = String::new();
        for c in self.calls() {
            let kind = match c.tag {
                STATUS => "status",
                REFRESH => "refresh",
                CHECKPOINT if c.plain_checkpoint() => "checkpoint",
                CHECKPOINT => "readers",
                15 => "explicit",
                7 => "stats",
                _ => "other",
            };
            let reply: String = c.reply.chars().take(240).collect();
            let took = c
                .took
                .map_or("open".into(), |t| format!("{} ms", t.as_millis()));
            out.push_str(&format!(
                "\n  {:>5} ms +{took:>7} {kind:<10} {reply}",
                c.at.as_millis()
            ));
        }
        out
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.accept.take() {
            let _ = t.join();
        }
    }
}

/// The real daemon socket in the test's runtime directory.
fn real_socket(home: &Path) -> PathBuf {
    let by = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(sock) = fs::read_dir(home.join("squeal"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "sock"))
        {
            return sock;
        }
        assert!(Instant::now() < by, "no daemon socket under {home:?}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn frame(buf: &[u8]) -> Option<(&[u8], &[u8])> {
    let len = u32::from_be_bytes(buf.get(..4)?.try_into().ok()?) as usize;
    let body = buf.get(4..4 + len)?;
    Some((body, &buf[4 + len..]))
}

/// One connection: the greeting and reply flow back as they arrive; the
/// request waits for the rule.
fn relay(
    mut client: UnixStream,
    real: &Path,
    started: Instant,
    rule: &Rule,
    log: &Mutex<Vec<Call>>,
) {
    let Ok(up) = UnixStream::connect(real) else {
        return;
    };
    let (mut up_read, mut client_write) = (up.try_clone().unwrap(), client.try_clone().unwrap());
    let back = thread::spawn(move || {
        let mut seen = vec![];
        let mut chunk = [0; 65536];
        while let Ok(n) = up_read.read(&mut chunk) {
            if n == 0 || client_write.write_all(&chunk[..n]).is_err() {
                break;
            }
            seen.extend_from_slice(&chunk[..n]);
        }
        let _ = client_write.shutdown(Shutdown::Write);
        seen
    });
    let mut up = up;
    let mut head = [0; 4];
    let mut request = None;
    if client.read_exact(&mut head).is_ok() {
        let mut body = vec![0; u32::from_be_bytes(head) as usize];
        if client.read_exact(&mut body).is_ok() && !body.is_empty() {
            let at = started.elapsed();
            let mut calls = log.lock().unwrap();
            calls.push(Call {
                tag: body[0],
                body: String::from_utf8_lossy(&body[1..]).into_owned(),
                at,
                took: None,
                reply: String::new(),
            });
            let (index, text) = (calls.len() - 1, calls[calls.len() - 1].body.clone());
            drop(calls);
            rule(body[0], &text, at);
            if up.write_all(&head).is_ok() && up.write_all(&body).is_ok() {
                request = Some((index, at));
            }
        }
    }
    // Keep the request side open until the client leaves: an early EOF
    // could read as a cancelled call.
    let mut rest = [0; 4096];
    while matches!(client.read(&mut rest), Ok(n) if n > 0) {}
    let _ = up.shutdown(Shutdown::Write);
    let seen = back.join().unwrap_or_default();
    if let Some((index, at)) = request {
        let call = &mut log.lock().unwrap()[index];
        call.reply = frame(&seen)
            .and_then(|(_, rest)| frame(rest))
            .map(|(r, _)| String::from_utf8_lossy(r).into_owned())
            .unwrap_or_default();
        call.took = Some(started.elapsed() - at);
    }
}
