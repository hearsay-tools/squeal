//! A test-side relay in front of a clone's socket (beta.5 R6, 032-348).
//! The CLI under test reaches the daemon through the relay by its own
//! `XDG_RUNTIME_DIR`, so no product switch is needed. A rule runs before
//! each request is forwarded: it can delay one kind of call, and it can
//! mark a pass's proof checkpoint as moved, which flips that reply's
//! `pending` so the pass sees its cut change under it. Every call is
//! logged with its timing and the reply the CLI saw, which the tests print
//! when they fail (macOS CI has no other per-pass timing).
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
    /// Rule delay plus round trip to the reply's arrival at the relay;
    /// `None` while no reply arrived.
    pub took: Option<Duration>,
    /// The reply frame's JSON as the CLI saw it, logged before the CLI could
    /// read it; empty when no reply arrived.
    pub reply: String,
    /// The rule marked this reply as moved.
    pub moved: bool,
    /// 1 for a pass's own before checkpoint, 2 for its proof, else 0.
    pub checkpoint: usize,
}

impl Call {
    /// A pass's own before or proof checkpoint (no files), not a reader query.
    pub fn plain_checkpoint(&self) -> bool {
        self.tag == CHECKPOINT && self.body.ends_with(",[]]]")
    }
    pub fn checkpoint_proof(&self) -> bool {
        self.checkpoint == 2
    }
}

/// A request about to be forwarded.
pub(super) struct Seen {
    pub tag: u8,
    /// When this pass's `Status` or `Refresh` call arrived.
    pub pass: Duration,
    /// 1 for the pass's own before checkpoint, 2 for its proof, else 0.
    pub checkpoint: usize,
}

/// Runs before a request is forwarded; it may sleep. `true` marks the
/// reply as moved.
pub(super) type Rule = dyn Fn(&Seen) -> bool + Send + Sync;

/// The pass the CLI is in: its call's arrival and plain checkpoints since.
type Pass = Mutex<(Duration, usize)>;

pub(super) struct Relay {
    runtime: tempfile::TempDir,
    started: Instant,
    log: Arc<Mutex<Vec<Call>>>,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
}

impl Relay {
    pub fn new(r: &Repo, rule: impl Fn(&Seen) -> bool + Send + Sync + 'static) -> Self {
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
        let pass: Arc<Pass> = Arc::default();
        let accept = {
            let (log, stop) = (log.clone(), stop.clone());
            thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((client, _)) => {
                            let (real, log, rule) = (real.clone(), log.clone(), rule.clone());
                            let pass = pass.clone();
                            thread::spawn(move || {
                                relay(client, &real, started, &*rule, &log, &pass)
                            });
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
            let mark = if c.moved { " MOVED" } else { "" };
            out.push_str(&format!(
                "\n  {:>5} ms +{took:>7} {kind:<10}{mark} {reply}",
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

/// One length-prefixed frame, header included; `None` at EOF.
fn read_frame(stream: &mut UnixStream) -> Option<Vec<u8>> {
    let mut frame = vec![0; 4];
    stream.read_exact(&mut frame).ok()?;
    let len = u32::from_be_bytes(frame[..4].try_into().ok()?) as usize;
    frame.resize(4 + len, 0);
    stream.read_exact(&mut frame[4..]).ok()?;
    Some(frame)
}

/// The reply with its first `"pending":` flipped, re-framed.
fn moved(reply: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(&reply[4..]);
    let text = if text.contains("\"pending\":false") {
        text.replacen("\"pending\":false", "\"pending\":true", 1)
    } else {
        text.replacen("\"pending\":true", "\"pending\":false", 1)
    };
    let mut out = (text.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(text.as_bytes());
    out
}

/// One connection: the greeting flows back as it arrives, the request waits
/// for the rule, and the reply is logged before it goes back to the CLI, as
/// the rule marked it. So once the CLI has read a reply, the log holds it.
fn relay(
    mut client: UnixStream,
    real: &Path,
    started: Instant,
    rule: &Rule,
    log: &Mutex<Vec<Call>>,
    pass: &Pass,
) {
    let Ok(mut up) = UnixStream::connect(real) else {
        return;
    };
    let (mut up_read, mut client_write) = (up.try_clone().unwrap(), client.try_clone().unwrap());
    // The logged call and its mark, sent before the request goes upstream,
    // so before its reply.
    let (mark, marked) = std::sync::mpsc::channel::<(usize, bool)>();
    thread::scope(|scope| {
        scope.spawn(move || {
            let hello = read_frame(&mut up_read)?;
            client_write.write_all(&hello).ok()?;
            let (index, flip) = marked.recv().ok()?;
            let reply = read_frame(&mut up_read)?;
            let reply = if flip { moved(&reply) } else { reply };
            {
                let call = &mut log.lock().unwrap()[index];
                call.reply = String::from_utf8_lossy(&reply[4..]).into_owned();
                call.took = Some(started.elapsed() - call.at);
            }
            let _ = client_write.write_all(&reply);
            let _ = client_write.shutdown(Shutdown::Write);
            Some(())
        });
        if let Some(frame) = read_frame(&mut client)
            && frame.len() > 4
        {
            let (tag, at) = (frame[4], started.elapsed());
            let body = String::from_utf8_lossy(&frame[5..]).into_owned();
            let (call, checkpoint) = {
                let mut p = pass.lock().unwrap();
                if tag == STATUS || tag == REFRESH {
                    *p = (at, 0);
                }
                let plain = tag == CHECKPOINT && body.ends_with(",[]]]");
                if plain {
                    p.1 += 1;
                }
                (p.0, if plain && p.1 <= 2 { p.1 } else { 0 })
            };
            let index = {
                let mut calls = log.lock().unwrap();
                calls.push(Call {
                    tag,
                    body,
                    at,
                    took: None,
                    reply: String::new(),
                    moved: false,
                    checkpoint,
                });
                calls.len() - 1
            };
            let flip = rule(&Seen {
                tag,
                pass: call,
                checkpoint,
            });
            log.lock().unwrap()[index].moved = flip;
            let _ = mark.send((index, flip));
            let _ = up.write_all(&frame);
        }
        drop(mark);
        // Keep the request side open until the client leaves: an early EOF
        // could read as a cancelled call.
        let mut rest = [0; 4096];
        while matches!(client.read(&mut rest), Ok(n) if n > 0) {}
        let _ = up.shutdown(Shutdown::Write);
    });
}
